//! Outlook `.msg` → Markdown: headers, body (plain text, or HTML converted),
//! and attachment names. Attachments are listed, never opened or saved.

use std::io::{Cursor, Read};

use super::native::html_to_markdown;
use crate::{ConvertError, ConvertOptions};

/// Biggest property stream we read (bodies included).
const MAX_STREAM: u64 = 32 * 1024 * 1024;

/// Markdown, title (subject) and warnings for an Outlook message.
pub(crate) fn convert(
    data: &[u8],
    opts: &ConvertOptions,
) -> Result<(String, Option<String>, Vec<String>), ConvertError> {
    convert_capped(data, opts, MAX_STREAM)
}

fn convert_capped(
    data: &[u8],
    opts: &ConvertOptions,
    max: u64,
) -> Result<(String, Option<String>, Vec<String>), ConvertError> {
    let cf = cfb::CompoundFile::open(Cursor::new(data))
        .map_err(|e| ConvertError::InvalidDocument(format!("MSG: {e}")))?;
    let mut m = Msg {
        cf,
        max,
        warnings: Vec::new(),
        ansi: encoding_rs::WINDOWS_1252,
    };
    m.ansi = m.codepage();
    let subject = m.text("", "0037");
    let from_name = m.text("", "0C1A");
    let from_addr = m.text("", "0C1F").or_else(|| m.text("", "5D01"));
    let to = m.text("", "0E04");
    let cc = m.text("", "0E03");
    let date = m.text("", "007D").and_then(|h| header_date(&h));
    let body = m.text("", "1000");
    let html = m.stream("/__substg1.0_10130102");

    let mut md = String::from("# Email Message\n\n");
    let from = match (from_name, from_addr) {
        (Some(n), Some(a)) if n != a => Some(format!("{n} <{a}>")),
        (n, a) => n.or(a),
    };
    let headers = [
        ("From", from),
        ("To", to),
        ("Cc", cc),
        ("Subject", subject.clone()),
        ("Date", date),
    ];
    for (label, value) in headers {
        if let Some(v) = value.filter(|v| !v.trim().is_empty()) {
            md.push_str(&format!("**{label}:** {}\n", v.trim()));
        }
    }
    let content = match (body, html) {
        (Some(b), _) if !b.trim().is_empty() => b,
        (_, Some(h)) => {
            let html = decode_html(&h, m.ansi);
            html_to_markdown(html.as_bytes(), opts).unwrap_or_else(|e| {
                m.warnings
                    .push(format!("Could not read the HTML body: {e}"));
                String::new()
            })
        }
        _ => String::new(),
    };
    md.push_str(&format!("\n## Content\n\n{}\n", content.trim()));
    let attachments = m.attachment_names();
    if !attachments.is_empty() {
        md.push_str("\n## Attachments\n\n");
        for a in attachments {
            md.push_str(&format!("- {a}\n"));
        }
    }
    Ok((md, subject, m.warnings))
}

struct Msg<'a> {
    cf: cfb::CompoundFile<Cursor<&'a [u8]>>,
    max: u64,
    warnings: Vec<String>,
    /// Encoding of 8-bit (`001E`) strings: the message's code page.
    ansi: &'static encoding_rs::Encoding,
}

impl Msg<'_> {
    /// A stream's bytes; `None` if absent. Over-limit streams are cut with a
    /// warning, read errors are reported, never silently dropped.
    fn stream(&mut self, path: &str) -> Option<Vec<u8>> {
        let s = match self.cf.open_stream(path) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(e) => {
                self.warnings.push(format!("Could not read {path}: {e}"));
                return None;
            }
        };
        let mut buf = Vec::new();
        if let Err(e) = s.take(self.max.saturating_add(1)).read_to_end(&mut buf) {
            self.warnings.push(format!("Could not read {path}: {e}"));
            return None;
        }
        if buf.len() as u64 > self.max {
            buf.truncate(self.max as usize);
            self.warnings.push(format!(
                "Part of the message was longer than {} MB and was cut.",
                self.max / (1024 * 1024)
            ));
        }
        Some(buf)
    }

    /// String property `tag` (4 hex digits): UTF-16 (`001F`) or 8-bit (`001E`).
    fn text(&mut self, dir: &str, tag: &str) -> Option<String> {
        if let Some(b) = self.stream(&format!("{dir}/__substg1.0_{tag}001F")) {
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
        let b = self.stream(&format!("{dir}/__substg1.0_{tag}001E"))?;
        Some(self.ansi.decode(&b).0.trim_end_matches('\0').to_string())
    }

    /// The message code page (PidTagMessageCodepage, else PidTagInternetCodepage)
    /// from the fixed-size property stream; Windows-1252 when absent or unknown.
    fn codepage(&mut self) -> &'static encoding_rs::Encoding {
        let Some(props) = self.stream("/__properties_version1.0") else {
            return encoding_rs::WINDOWS_1252;
        };
        // 32-byte header, then 16-byte entries: tag (id << 16 | type), flags, 8-byte value.
        let find = |want: u32| {
            props.get(32..)?.chunks_exact(16).find_map(|e| {
                let tag = u32::from_le_bytes([e[0], e[1], e[2], e[3]]);
                (tag == want).then(|| u32::from_le_bytes([e[8], e[9], e[10], e[11]]))
            })
        };
        find(0x3FFD_0003)
            .or_else(|| find(0x3FDE_0003))
            .and_then(|cp| u16::try_from(cp).ok())
            .and_then(codepage::to_encoding)
            .unwrap_or(encoding_rs::WINDOWS_1252)
    }

    fn attachment_names(&mut self) -> Vec<String> {
        let dirs: Vec<String> = self
            .cf
            .read_root_storage()
            .filter(|e| e.name().starts_with("__attach_version1.0_"))
            .map(|e| e.path().to_string_lossy().into_owned())
            .collect();
        dirs.iter()
            .filter_map(|d| self.text(d, "3707").or_else(|| self.text(d, "3704")))
            .filter(|n| !n.trim().is_empty())
            .collect()
    }
}

/// HTML body bytes as text: UTF-8 if valid, else the `<meta charset>` label,
/// else the message code page.
fn decode_html(bytes: &[u8], fallback: &'static encoding_rs::Encoding) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(2048)]).to_ascii_lowercase();
    let label = head.split("charset=").nth(1).map(|r| {
        r.trim_start_matches(['"', '\''])
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .next()
            .unwrap_or("")
            .to_string()
    });
    let enc = label
        .and_then(|l| encoding_rs::Encoding::for_label(l.as_bytes()))
        .unwrap_or(fallback);
    enc.decode(bytes).0.into_owned()
}

/// `Date:` line from the transport headers.
fn header_date(headers: &str) -> Option<String> {
    headers
        .lines()
        .find_map(|l| l.strip_prefix("Date:").map(|d| d.trim().to_string()))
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
        let (md, title, w) = convert(&sample_msg(), &ConvertOptions::default()).unwrap();
        assert!(w.is_empty(), "{w:?}");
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

    #[test]
    fn ansi_strings_use_the_message_codepage() {
        let mut cf = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
        let (subject, _, _) = encoding_rs::WINDOWS_1252.encode("café costs € 5");
        cf.create_stream("/__substg1.0_0037001E")
            .unwrap()
            .write_all(&subject)
            .unwrap();
        let mut props = vec![0u8; 32];
        props.extend(0x3FFD_0003u32.to_le_bytes());
        props.extend([0; 4]);
        props.extend(1252u32.to_le_bytes());
        props.extend([0; 4]);
        cf.create_stream("/__properties_version1.0")
            .unwrap()
            .write_all(&props)
            .unwrap();
        cf.flush().unwrap();
        let data = cf.into_inner().into_inner();
        let (_, title, _) = convert(&data, &ConvertOptions::default()).unwrap();
        assert_eq!(title.as_deref(), Some("café costs € 5"));
    }

    #[test]
    fn oversized_parts_are_cut_with_a_warning() {
        let mut cf = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
        let body = format!("{}END_OF_MESSAGE", "x".repeat(100));
        cf.create_stream("/__substg1.0_1000001F")
            .unwrap()
            .write_all(&utf16(&body))
            .unwrap();
        cf.flush().unwrap();
        let data = cf.into_inner().into_inner();
        let (md, _, w) = convert_capped(&data, &ConvertOptions::default(), 64).unwrap();
        assert!(!md.contains("END_OF_MESSAGE"));
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("was cut"), "{w:?}");
    }

    #[test]
    fn ansi_html_body_is_decoded() {
        let mut cf = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
        let html = r#"<html><head><meta charset="windows-1252"></head><body><p>KEEP_BODY café</p></body></html>"#;
        let (bytes, _, _) = encoding_rs::WINDOWS_1252.encode(html);
        cf.create_stream("/__substg1.0_10130102")
            .unwrap()
            .write_all(&bytes)
            .unwrap();
        cf.flush().unwrap();
        let data = cf.into_inner().into_inner();
        let (md, _, w) = convert(&data, &ConvertOptions::default()).unwrap();
        assert!(md.contains("KEEP_BODY café"), "{md}");
        assert!(w.is_empty(), "{w:?}");
    }
}
