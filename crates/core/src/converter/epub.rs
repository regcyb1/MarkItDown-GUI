//! EPUB → Markdown: the book's chapters in reading order (OPF spine), each
//! XHTML chapter converted like HTML. Only files inside the archive are read.

use std::io::{Cursor, Read};

use zip::ZipArchive;

use super::native::html_to_markdown;
use super::xml::elements;
use crate::{ConvertError, ConvertOptions};

/// Markdown, title and warnings for an EPUB.
pub(crate) fn convert(
    data: &[u8],
    opts: &ConvertOptions,
) -> Result<(String, Option<String>, Vec<String>), ConvertError> {
    let bad = |m: String| ConvertError::InvalidDocument(format!("EPUB: {m}"));
    let mut zip = ZipArchive::new(Cursor::new(data)).map_err(|e| bad(e.to_string()))?;
    let cap = opts.max_unzipped_bytes;
    let container = read_text(&mut zip, "META-INF/container.xml", cap).map_err(bad)?;
    let opf_path = elements(&container)
        .map_err(bad)?
        .into_iter()
        .find(|e| e.name == "rootfile")
        .and_then(|e| e.attr("full-path").map(str::to_string))
        .ok_or_else(|| bad("no package file".into()))?;
    let opf = elements(&read_text(&mut zip, &opf_path, cap).map_err(bad)?).map_err(bad)?;
    let first = |name: &str| {
        opf.iter()
            .find(|e| e.name == name && !e.text.trim().is_empty())
            .map(|e| e.text.trim().to_string())
    };
    let (title, author) = (first("title"), first("creator"));
    let base = opf_path.rsplit_once('/').map_or("", |(dir, _)| dir);
    let href_of = |id: &str| {
        opf.iter()
            .find(|e| e.name == "item" && e.attr("id") == Some(id))
            .and_then(|e| e.attr("href"))
    };
    let mut md = String::new();
    if let Some(t) = &title {
        md.push_str(&format!("# {t}\n\n"));
    }
    if let Some(a) = &author {
        md.push_str(&format!("**Author:** {a}\n\n"));
    }
    let mut warnings = Vec::new();
    // Each chapter file is converted once, and all chapters together stay within
    // the unzipped-size budget (a spine can name one big file many times).
    let (mut done, mut used) = (std::collections::HashSet::new(), 0u64);
    for idref in opf
        .iter()
        .filter(|e| e.name == "itemref")
        .filter_map(|e| e.attr("idref"))
    {
        let Some(path) = href_of(idref).and_then(|h| resolve(base, h)) else {
            warnings.push(format!("EPUB chapter \"{idref}\" is missing."));
            continue;
        };
        if !done.insert(path.clone()) {
            continue;
        }
        let chapter = read_bytes(&mut zip, &path, cap.saturating_sub(used)).and_then(|b| {
            used += b.len() as u64;
            html_to_markdown(&b, opts)
        });
        if used >= cap {
            warnings.push("EPUB is larger than the size limit; the rest was skipped.".into());
            break;
        }
        match chapter {
            Ok(text) if !text.trim().is_empty() => {
                md.push_str(text.trim());
                md.push_str("\n\n");
            }
            Ok(_) => {}
            Err(e) => warnings.push(format!("EPUB chapter {path}: {e}")),
        }
    }
    Ok((md, title, warnings))
}

/// `href` relative to `base` inside the archive; `None` if it escapes it.
fn resolve(base: &str, href: &str) -> Option<String> {
    let href = href.split('#').next().unwrap_or(href);
    let href = percent_decode(href);
    let mut parts: Vec<&str> = base.split('/').filter(|p| !p.is_empty()).collect();
    for part in href.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(crate) fn read_bytes(
    zip: &mut ZipArchive<Cursor<&[u8]>>,
    name: &str,
    cap: u64,
) -> Result<Vec<u8>, String> {
    let f = zip.by_name(name).map_err(|e| format!("{name}: {e}"))?;
    let mut buf = Vec::new();
    f.take(cap.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|e| format!("{name}: {e}"))?;
    if buf.len() as u64 > cap {
        return Err(format!("{name} is too large"));
    }
    Ok(buf)
}

fn read_text(zip: &mut ZipArchive<Cursor<&[u8]>>, name: &str, cap: u64) -> Result<String, String> {
    read_bytes(zip, name, cap).map(|b| String::from_utf8_lossy(&b).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hrefs_resolve_inside_the_archive_only() {
        assert_eq!(
            resolve("OEBPS", "text/ch1.xhtml#top").as_deref(),
            Some("OEBPS/text/ch1.xhtml")
        );
        assert_eq!(
            resolve("OEBPS/a", "../b%20c.xhtml").as_deref(),
            Some("OEBPS/b c.xhtml")
        );
        assert_eq!(resolve("", "ch.xhtml").as_deref(), Some("ch.xhtml"));
        assert_eq!(resolve("OEBPS", "../../etc/passwd"), None);
        assert_eq!(percent_decode("100%"), "100%");
    }

    #[test]
    fn book_in_spine_order() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/epub/sample.epub");
        let (md, title, w) =
            convert(&std::fs::read(p).unwrap(), &ConvertOptions::default()).unwrap();
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(title.as_deref(), Some("Garden Diary"));
        let one = md.find("# Chapter One").unwrap();
        assert!(
            md.starts_with("# Garden Diary\n\n**Author:** Sample Author\n\n"),
            "{md}"
        );
        assert!(one < md.find("# Chapter Two").unwrap(), "{md}");
        assert!(convert(b"PK\x03\x04 not a zip", &ConvertOptions::default()).is_err());
    }
}

#[cfg(test)]
mod budget_tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn repeated_spine_entries_are_converted_once() {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let o = zip::write::SimpleFileOptions::default();
        let mut put = |n: &str, d: &str| {
            w.start_file(n, o).unwrap();
            w.write_all(d.as_bytes()).unwrap();
        };
        put("mimetype", "application/epub+zip");
        put(
            "META-INF/container.xml",
            r#"<container><rootfiles><rootfile full-path="p.opf"/></rootfiles></container>"#,
        );
        let refs = r#"<itemref idref="c"/>"#.repeat(100);
        put(
            "p.opf",
            &format!(
                r#"<package><manifest><item id="c" href="c.html"/></manifest><spine>{refs}</spine></package>"#
            ),
        );
        put("c.html", "<p>ONCE</p>");
        let data = w.finish().unwrap().into_inner();
        let (md, _, _) = convert(&data, &ConvertOptions::default()).unwrap();
        assert_eq!(md.matches("ONCE").count(), 1, "{md}");
    }
}
