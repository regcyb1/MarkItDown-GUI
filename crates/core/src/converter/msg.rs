//! Outlook `.msg` → Markdown: headers, body (plain text, or HTML converted),
//! and attachment names. Attachments are listed, never opened or saved.

use std::io::{Cursor, Read};

use super::native::html_to_markdown;
use crate::{ConvertError, ConvertOptions};

/// Biggest property stream we read (bodies included).
const MAX_STREAM: u64 = 32 * 1024 * 1024;

/// Markdown and title (subject) for an Outlook message.
pub(crate) fn convert(
    data: &[u8],
    opts: &ConvertOptions,
) -> Result<(String, Option<String>), ConvertError> {
    let mut cf = cfb::CompoundFile::open(Cursor::new(data))
        .map_err(|e| ConvertError::InvalidDocument(format!("MSG: {e}")))?;
    let mut prop = |dir: &str, tag: &str| string_prop(&mut cf, dir, tag);
    let subject = prop("", "0037");
    let from_name = prop("", "0C1A");
    let from_addr = prop("", "0C1F").or_else(|| prop("", "5D01"));
    let to = prop("", "0E04");
    let cc = prop("", "0E03");
    let date = prop("", "007D").and_then(|h| header_date(&h));
    let body = prop("", "1000");
    let html = binary_prop(&mut cf, "", "1013");

    let mut md = String::from("# Email Message\n\n");
    let from = match (from_name, from_addr) {
        (Some(n), Some(a)) if n != a => Some(format!("{n} <{a}>")),
        (n, a) => n.or(a),
    };
    for (label, value) in [
        ("From", from),
        ("To", to),
        ("Cc", cc),
        ("Subject", subject.clone()),
        ("Date", date),
    ] {
        if let Some(v) = value.filter(|v| !v.trim().is_empty()) {
            md.push_str(&format!("**{label}:** {}\n", v.trim()));
        }
    }
    let content = match (body, html) {
        (Some(b), _) if !b.trim().is_empty() => b,
        (_, Some(h)) => html_to_markdown(&h, opts).unwrap_or_default(),
        _ => String::new(),
    };
    md.push_str(&format!("\n## Content\n\n{}\n", content.trim()));
    let attachments = attachment_names(&mut cf);
    if !attachments.is_empty() {
        md.push_str("\n## Attachments\n\n");
        for a in attachments {
            md.push_str(&format!("- {a}\n"));
        }
    }
    Ok((md, subject))
}

fn read_stream(cf: &mut cfb::CompoundFile<Cursor<&[u8]>>, path: &str) -> Option<Vec<u8>> {
    let s = cf.open_stream(path).ok()?;
    let mut buf = Vec::new();
    s.take(MAX_STREAM).read_to_end(&mut buf).ok()?;
    Some(buf)
}

/// A string property `tag` (4 hex digits): UTF-16 (`001F`) or 8-bit (`001E`).
fn string_prop(cf: &mut cfb::CompoundFile<Cursor<&[u8]>>, dir: &str, tag: &str) -> Option<String> {
    if let Some(b) = read_stream(cf, &format!("{dir}/__substg1.0_{tag}001F")) {
        let units: Vec<u16> = b
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return Some(
            String::from_utf16_lossy(&units)
                .trim_end_matches('\0')
                .to_string(),
        );
    }
    read_stream(cf, &format!("{dir}/__substg1.0_{tag}001E")).map(|b| {
        String::from_utf8_lossy(&b)
            .trim_end_matches('\0')
            .to_string()
    })
}

fn binary_prop(cf: &mut cfb::CompoundFile<Cursor<&[u8]>>, dir: &str, tag: &str) -> Option<Vec<u8>> {
    read_stream(cf, &format!("{dir}/__substg1.0_{tag}0102"))
}

/// `Date:` line from the transport headers.
fn header_date(headers: &str) -> Option<String> {
    headers
        .lines()
        .find_map(|l| l.strip_prefix("Date:").map(|d| d.trim().to_string()))
}

fn attachment_names(cf: &mut cfb::CompoundFile<Cursor<&[u8]>>) -> Vec<String> {
    let dirs: Vec<String> = cf
        .read_root_storage()
        .filter(|e| e.name().starts_with("__attach_version1.0_"))
        .map(|e| e.path().to_string_lossy().into_owned())
        .collect();
    dirs.iter()
        .filter_map(|d| string_prop(cf, d, "3707").or_else(|| string_prop(cf, d, "3704")))
        .filter(|n| !n.trim().is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn utf16(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    /// A minimal Outlook message built with the same OLE library.
    fn sample_msg() -> Vec<u8> {
        let mut cf = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
        let put = |cf: &mut cfb::CompoundFile<Cursor<Vec<u8>>>, path: &str, data: &[u8]| {
            cf.create_stream(path).unwrap().write_all(data).unwrap();
        };
        put(&mut cf, "/__substg1.0_0037001F", &utf16("Plot rota"));
        put(&mut cf, "/__substg1.0_0C1A001F", &utf16("Sam Gardener"));
        put(&mut cf, "/__substg1.0_0C1F001F", &utf16("sam@example.com"));
        put(&mut cf, "/__substg1.0_0E04001F", &utf16("Club Members"));
        put(
            &mut cf,
            "/__substg1.0_007D001F",
            &utf16("X-A: b\r\nDate: Mon, 6 May 2024 09:00:00 +0000\r\n"),
        );
        put(
            &mut cf,
            "/__substg1.0_1000001F",
            &utf16("Please water bed 3 on Tuesday."),
        );
        cf.create_storage("/__attach_version1.0_#00000000").unwrap();
        put(
            &mut cf,
            "/__attach_version1.0_#00000000/__substg1.0_3707001F",
            &utf16("rota.xlsx"),
        );
        cf.flush().unwrap();
        cf.into_inner().into_inner()
    }

    #[test]
    fn email_headers_body_and_attachments() {
        let (md, title) = convert(&sample_msg(), &ConvertOptions::default()).unwrap();
        assert_eq!(title.as_deref(), Some("Plot rota"));
        assert_eq!(
            md,
            "# Email Message\n\n**From:** Sam Gardener <sam@example.com>\n**To:** Club Members\n\
             **Subject:** Plot rota\n**Date:** Mon, 6 May 2024 09:00:00 +0000\n\n## Content\n\n\
             Please water bed 3 on Tuesday.\n\n## Attachments\n\n- rota.xlsx\n"
        );
        assert_eq!(
            crate::detect_format(&sample_msg(), None),
            crate::Format::Msg
        );
        assert!(convert(b"not ole", &ConvertOptions::default()).is_err());
    }
}
