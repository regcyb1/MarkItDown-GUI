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
        "ipynb" => return Format::Ipynb,
        "rss" | "atom" => return Format::Rss,
        "xml" => return xml_kind(bytes),
        e if crate::CODE_EXTENSIONS.contains(&e) => return Format::Code,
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
    } else if has("META-INF/container.xml") && has("mimetype") {
        Format::Epub
    } else {
        Format::Zip
    }
}

fn detect_ole(bytes: &[u8], ext: &str) -> Format {
    match ext {
        "xls" => Format::Xls,
        "msg" => Format::Msg,
        "" if contains_utf16(bytes, "Workbook") || contains_utf16(bytes, "Book") => Format::Xls,
        "" if contains_utf16(bytes, "__substg1.0_") => Format::Msg,
        // .doc, .ppt and other OLE files: python backend only.
        _ => Format::Unknown,
    }
}

/// RSS/Atom feeds vs other XML, by the document's root element.
fn xml_kind(bytes: &[u8]) -> Format {
    use quick_xml::events::Event;
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(64 * 1024)]);
    let mut reader = quick_xml::Reader::from_str(&head);
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let root = String::from_utf8_lossy(e.local_name().as_ref()).to_ascii_lowercase();
                // RDF is a feed (RSS 1.0) only when it declares the RSS 1.0 namespace.
                let rss1 = || {
                    e.attributes()
                        .flatten()
                        .any(|a| a.value.as_ref() == b"http://purl.org/rss/1.0/")
                };
                return match root.as_str() {
                    "rss" | "feed" => Format::Rss,
                    "rdf" if rss1() => Format::Rss,
                    _ => Format::Xml,
                };
            }
            Ok(Event::Eof) | Err(_) => return Format::Xml,
            Ok(_) => {} // declaration, comments, doctype, whitespace
        }
    }
}

/// A Jupyter notebook: top-level `cells` array and `nbformat` key.
fn is_notebook(text: &str) -> bool {
    // Cheap pre-check before parsing the whole document.
    if !(text.contains("\"cells\"") && text.contains("\"nbformat\"")) {
        return false;
    }
    serde_json::from_str::<serde_json::Value>(text)
        .is_ok_and(|v| v.get("cells").is_some_and(|c| c.is_array()) && v.get("nbformat").is_some())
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
    } else if head.starts_with("<?xml") || head.starts_with("<rss") || head.starts_with("<feed") {
        xml_kind(bytes)
    } else if t.starts_with('{') && is_notebook(t) {
        Format::Ipynb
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
            ("epub/sample.epub", "epub", Format::Epub),
            ("zip/sample.zip", "zip", Format::Zip),
            ("rss/sample.rss", "rss", Format::Rss),
            ("rss/feed.atom", "atom", Format::Rss),
            ("ipynb/sample.ipynb", "ipynb", Format::Ipynb),
            ("xml/sample.xml", "xml", Format::Xml),
            ("py/sample.py", "py", Format::Code),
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

    #[test]
    fn new_formats_by_content_alone() {
        assert_eq!(
            detect_format(&fixture("epub/sample.epub"), None),
            Format::Epub
        );
        assert_eq!(
            detect_format(&fixture("zip/sample.zip"), Some("bin")),
            Format::Zip
        );
        assert_eq!(detect_format(&fixture("rss/feed.atom"), None), Format::Rss);
        assert_eq!(detect_format(&fixture("xml/sample.xml"), None), Format::Xml);
        assert_eq!(
            detect_format(&fixture("ipynb/sample.ipynb"), None),
            Format::Ipynb
        );
        assert_eq!(
            detect_format(br#"{"cells": 1}"#, None),
            Format::Json,
            "needs nbformat too"
        );
        let nested = br#"{"report":{"cells":[],"nbformat":4},"message":"KEEP"}"#;
        assert_eq!(
            detect_format(nested, None),
            Format::Json,
            "keys must be top-level"
        );
        let commented =
            br#"<?xml version="1.0"?><settings><!-- <feed> --><secret>KEEP</secret></settings>"#;
        assert_eq!(detect_format(commented, None), Format::Xml);
        let rss = br#"<?xml version="1.0"?><!-- x --><rss version="2.0"/>"#;
        assert_eq!(detect_format(rss, None), Format::Rss);
        assert_eq!(
            detect_format(br#"<rss version="2.0"><channel/></rss>"#, None),
            Format::Rss
        );
        assert_eq!(detect_format(b"<settings/>", Some("xml")), Format::Xml);
        let rdf = br#"<?xml version="1.0"?><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns:dc="http://purl.org/dc/elements/1.1/"><rdf:Description><dc:title>KEEP</dc:title></rdf:Description></rdf:RDF>"#;
        assert_eq!(detect_format(rdf, Some("xml")), Format::Xml, "generic RDF");
        let rss1 = br#"<?xml version="1.0"?><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/"><channel><title>T</title></channel></rdf:RDF>"#;
        assert_eq!(detect_format(rss1, None), Format::Rss, "RSS 1.0");
    }
}
