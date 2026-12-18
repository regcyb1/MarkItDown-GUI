//! ZIP → Markdown: every supported file inside, each under `## File: <path>`.
//! Entry names are only labels; nothing is ever written to disk.

use std::io::Cursor;

use zip::ZipArchive;

use super::epub::read_bytes;
use super::native::NativeBackend;
use crate::{detect_format, ConvertError, ConvertOptions, Converter, Format};

/// Markdown and warnings for a ZIP archive.
pub(crate) fn convert(
    data: &[u8],
    opts: &ConvertOptions,
) -> Result<(String, Vec<String>), ConvertError> {
    let mut zip = ZipArchive::new(Cursor::new(data))
        .map_err(|e| ConvertError::InvalidDocument(format!("ZIP: {e}")))?;
    let mut names: Vec<String> = zip
        .file_names()
        .filter_map(|n| n.ok().map(|n| n.into_owned()))
        .collect();
    names.sort();
    let (mut md, mut warnings, mut skipped) = (String::new(), Vec::new(), Vec::new());
    for name in names {
        if name.ends_with('/') || name.starts_with("__MACOSX/") || base(&name).starts_with('.') {
            continue;
        }
        let bytes = match read_bytes(&mut zip, &name, opts.max_input_bytes) {
            Ok(b) => b,
            Err(e) => {
                warnings.push(e);
                continue;
            }
        };
        let ext = base(&name).rsplit_once('.').map(|(_, e)| e);
        let format = detect_format(&bytes, ext);
        // One level only: archives inside archives are listed, not opened.
        if matches!(format, Format::Zip | Format::Unknown) {
            skipped.push(name);
            continue;
        }
        match NativeBackend.convert(&bytes, format, ext, opts) {
            Ok(r) => {
                md.push_str(&format!("## File: {name}\n\n{}\n\n", r.markdown.trim()));
                warnings.extend(r.warnings.into_iter().map(|w| format!("{name}: {w}")));
            }
            Err(e) => warnings.push(format!("{name}: {e}")),
        }
    }
    if !skipped.is_empty() {
        warnings.push(format!(
            "Skipped (unsupported or nested archive): {}",
            skipped.join(", ")
        ));
    }
    Ok((md, warnings))
}

fn base(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in files {
            w.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn converts_entries_skips_nested_and_hidden() {
        let inner = zip_of(&[("x.csv", b"a,b\n1,2\n")]);
        let z = zip_of(&[
            ("b/notes.txt", b"hello"),
            ("a.csv", b"k,v\n1,2\n"),
            ("__MACOSX/._a.csv", b"junk"),
            ("nested.zip", &inner),
            ("song.mp3", b"ID3audio"),
        ]);
        let (md, w) = convert(&z, &ConvertOptions::default()).unwrap();
        assert!(md.starts_with("## File: a.csv\n\n| k | v |"), "{md}");
        assert!(md.contains("## File: b/notes.txt\n\nhello"), "{md}");
        assert!(!md.contains("MACOSX"), "{md}");
        assert_eq!(
            w,
            ["Skipped (unsupported or nested archive): nested.zip, song.mp3"]
        );
    }
}
