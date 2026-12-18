//! Format detection from magic bytes, ZIP contents and the file extension.

use std::io::Cursor;

use crate::Format;

const PDF_MAGIC: &[u8] = b"%PDF-";
const ZIP_MAGIC: &[u8] = b"PK\x03\x04";
const OLE_MAGIC: &[u8] = &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

/// Detect a document's format. Content wins over the extension, so a renamed
/// file is still detected correctly.
///
/// ```
/// use docdrop_core::{detect_format, Format};
/// assert_eq!(detect_format(b"%PDF-1.7 ...", Some("txt")), Format::Pdf);
/// assert_eq!(detect_format(b"a,b\n1,2\n", Some("csv")), Format::Csv);
/// ```
pub fn detect_format(bytes: &[u8], ext_hint: Option<&str>) -> Format {
    let ext = ext_hint
        .map(|e| e.trim_start_matches('.').to_ascii_lowercase())
        .unwrap_or_default();

    if bytes.starts_with(PDF_MAGIC) {
        return Format::Pdf;
    }
    if bytes.starts_with(ZIP_MAGIC) {
        return detect_zip(bytes);
    }
    if bytes.starts_with(OLE_MAGIC) {
        return detect_ole(bytes, &ext);
    }
    if is_image(bytes, &ext) {
        return Format::Image;
    }
    match ext.as_str() {
        "csv" => return Format::Csv,
        "json" => return Format::Json,
        "html" | "htm" | "xhtml" => return Format::Html,
        "txt" | "text" | "md" | "markdown" | "log" => return Format::Txt,
        "" => {}
        // A known binary/other extension whose magic bytes did not match.
        _ => return Format::Unknown,
    }
    sniff_text(bytes)
}

fn is_image(b: &[u8], ext: &str) -> bool {
    b.starts_with(b"\x89PNG\r\n\x1a\n")
        || b.starts_with(&[0xFF, 0xD8, 0xFF])
        || b.starts_with(b"GIF87a")
        || b.starts_with(b"GIF89a")
        || (b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP"))
        || b.starts_with(b"II*\0")
        || b.starts_with(b"MM\0*")
        // "BM" alone is too weak (text can start with it), so require the extension.
        || (b.starts_with(b"BM") && ext == "bmp")
}

fn detect_zip(bytes: &[u8]) -> Format {
    let Ok(archive) = zip::ZipArchive::new(Cursor::new(bytes)) else {
        return Format::Unknown;
    };
    let has = |name: &str| archive.index_for_name(name).is_some();
    if has("word/document.xml") {
        Format::Docx
    } else if has("ppt/presentation.xml") {
        Format::Pptx
    } else if has("xl/workbook.xml") {
        Format::Xlsx
    } else {
        Format::Unknown
    }
}

fn detect_ole(bytes: &[u8], ext: &str) -> Format {
    match ext {
        "xls" => Format::Xls,
        "" if contains_utf16(bytes, "Workbook") || contains_utf16(bytes, "Book") => Format::Xls,
        // .doc, .ppt, .msg and other OLE files: python backend only.
        _ => Format::Unknown,
    }
}

fn contains_utf16(bytes: &[u8], needle: &str) -> bool {
    let n: Vec<u8> = needle.bytes().flat_map(|b| [b, 0]).collect();
    bytes.windows(n.len()).any(|w| w == n.as_slice())
}

fn sniff_text(bytes: &[u8]) -> Format {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Format::Unknown;
    };
    let t = text.trim_start_matches('\u{feff}').trim_start();
    let head = t.get(..t.len().min(1024)).unwrap_or(t).to_ascii_lowercase();
    if head.starts_with("<!doctype html") || head.contains("<html") {
        Format::Html
    } else if t.starts_with('{') || t.starts_with('[') {
        Format::Json
    } else {
        Format::Txt
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(rel: &str) -> Vec<u8> {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(rel);
        std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
    }

    #[test]
    fn each_fixture_by_extension() {
        for (rel, ext, want) in [
            ("docx/sample.docx", "docx", Format::Docx),
            ("pptx/sample.pptx", "pptx", Format::Pptx),
            ("xlsx/sample.xlsx", "xlsx", Format::Xlsx),
            ("xls/sample.xls", "xls", Format::Xls),
            ("csv/sample.csv", "csv", Format::Csv),
            ("json/sample.json", "json", Format::Json),
            ("html/sample.html", "html", Format::Html),
            ("txt/sample.txt", "txt", Format::Txt),
            ("pdf/sample.pdf", "pdf", Format::Pdf),
            ("jpg/sample.jpg", "jpg", Format::Image),
            ("png/sample.png", "png", Format::Image),
        ] {
            assert_eq!(detect_format(&fixture(rel), Some(ext)), want, "{rel}");
        }
    }

    #[test]
    fn content_wins_over_extension() {
        assert_eq!(
            detect_format(&fixture("xlsx/sample.xlsx"), Some("docx")),
            Format::Xlsx
        );
        assert_eq!(
            detect_format(&fixture("docx/sample.docx"), Some(".PPTX")),
            Format::Docx
        );
        assert_eq!(
            detect_format(&fixture("pdf/sample.pdf"), Some("docx")),
            Format::Pdf
        );
    }

    #[test]
    fn no_hint_sniffs() {
        assert_eq!(
            detect_format(&fixture("pptx/sample.pptx"), None),
            Format::Pptx
        );
        assert_eq!(detect_format(&fixture("xls/sample.xls"), None), Format::Xls);
        assert_eq!(
            detect_format(&fixture("html/sample.html"), None),
            Format::Html
        );
        assert_eq!(
            detect_format(&fixture("json/sample.json"), None),
            Format::Json
        );
        assert_eq!(detect_format(b"hello", None), Format::Txt);
        assert_eq!(
            detect_format(&[0xff, 0xfe, 0x00, 0x01], None),
            Format::Unknown
        );
    }

    #[test]
    fn mismatches_are_unknown() {
        // Claims to be docx but is plain text; a bare zip that is not OOXML.
        assert_eq!(detect_format(b"not a zip", Some("docx")), Format::Unknown);
        assert_eq!(
            detect_format(b"PK\x03\x04garbage", Some("docx")),
            Format::Unknown
        );
        assert_eq!(detect_format(b"\x89PNG\r\n", Some("png")), Format::Unknown);
        assert_eq!(detect_format(b"BMW notes", None), Format::Txt);
        assert_eq!(
            detect_format(&fixture("png/sample.png"), Some("txt")),
            Format::Image
        );
        assert_eq!(
            detect_format(&fixture("xls/sample.xls"), Some("doc")),
            Format::Unknown
        );
    }
}
