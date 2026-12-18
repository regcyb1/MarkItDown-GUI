//! Pure-Rust backend: `anytomd` for Office/text formats, `pdf_oxide` for PDF,
//! and our own image metadata reader.

use std::sync::Arc;

use crate::limits::validate;
use crate::ocr::{self, OcrDescriber};
use crate::{ConvertError, ConvertOptions, ConvertResult, Converter, Format};

/// Converts Office, CSV, JSON, HTML, text, PDF and image files without Python.
///
/// ```
/// use docdrop_core::{Converter, ConvertOptions, Format, NativeBackend};
/// let r = NativeBackend.convert(b"a,b\n1,2\n", Format::Csv, None, &ConvertOptions::default()).unwrap();
/// assert!(r.markdown.contains("| a | b |"));
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct NativeBackend;

impl Converter for NativeBackend {
    fn name(&self) -> &'static str {
        "native"
    }

    fn supports(&self, format: Format) -> bool {
        format != Format::Unknown
    }

    fn convert(
        &self,
        input: &[u8],
        format: Format,
        ext_hint: Option<&str>,
        opts: &ConvertOptions,
    ) -> Result<ConvertResult, ConvertError> {
        if !self.supports(format) {
            return Err(ConvertError::UnsupportedFormat { format, hint: None });
        }
        validate(input, format, opts)?;
        let (markdown, title, warnings) = match format {
            Format::Pdf => {
                let (md, w) = super::pdf::convert(input, opts)?;
                (md, None, w)
            }
            Format::Image => {
                let (md, w) = super::image::convert(input, opts)?;
                (md, None, w)
            }
            Format::Epub => super::epub::convert(input, opts)?,
            Format::Zip => {
                let (md, w) = super::archive::convert(input, opts)?;
                (md, None, w)
            }
            Format::Rss => {
                let (md, title) = super::rss::convert(input, opts)?;
                (md, title, Vec::new())
            }
            Format::Msg => super::msg::convert(input, opts)?,
            Format::Code | Format::Xml => {
                // Kept verbatim in a fence: no reformatting, output ≈ input size.
                let ext = match format {
                    Format::Xml => "xml".to_string(),
                    _ => ext_hint
                        .map(|e| e.trim_start_matches('.').to_ascii_lowercase())
                        .unwrap_or_default(),
                };
                let text = match format {
                    Format::Xml => super::xml::decode(input),
                    _ => String::from_utf8_lossy(input),
                };
                (super::code::fence(&text, &ext), None, Vec::new())
            }
            _ => office_and_text(input, format, format.extension(), opts)?,
        };
        Ok(ConvertResult {
            markdown,
            title,
            format,
            backend_used: "native",
            warnings,
        })
    }
}

/// Everything else goes through `anytomd`.
fn office_and_text(
    input: &[u8],
    format: Format,
    ext: &str,
    opts: &ConvertOptions,
) -> Result<(String, Option<String>, Vec<String>), ConvertError> {
    {
        // Pictures inside DOCX/PPTX/XLSX get their OCR text as alt text. Only for
        // zip formats: anytomd fails on legacy .xls when a describer is set.
        let engine = if format.is_zip() {
            ocr::engine(opts)
        } else {
            Ok(None)
        };
        let describer: Option<Arc<dyn anytomd::ImageDescriber>> = match engine {
            Ok(None) => None,
            Ok(Some(e)) => Some(Arc::new(OcrDescriber::new(Ok(e)))),
            Err(problem) => Some(Arc::new(OcrDescriber::new(Err(problem)))),
        };
        let options = anytomd::ConversionOptions {
            max_input_bytes: usize::try_from(opts.max_input_bytes).unwrap_or(usize::MAX),
            max_uncompressed_zip_bytes: usize::try_from(opts.max_unzipped_bytes)
                .unwrap_or(usize::MAX),
            image_describer: describer,
            ..Default::default()
        };
        let r = anytomd::convert_bytes(input, ext, &options).map_err(|e| {
            ConvertError::ConversionFailed {
                backend: "native",
                message: e.to_string(),
            }
        })?;
        Ok((r.markdown, r.title, office_warnings(r.warnings)))
    }
}

/// HTML (bytes) → Markdown with the same limits as other conversions.
pub(crate) fn html_to_markdown(html: &[u8], opts: &ConvertOptions) -> Result<String, String> {
    let options = anytomd::ConversionOptions {
        max_input_bytes: usize::try_from(opts.max_input_bytes).unwrap_or(usize::MAX),
        ..Default::default()
    };
    anytomd::convert_bytes(html, "html", &options)
        .map(|r| r.markdown)
        .map_err(|e| e.to_string())
}

/// Drop "no text in picture" notes; collapse "OCR unavailable" and "too many
/// images" into one warning each.
fn office_warnings(raw: Vec<anytomd::ConversionWarning>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in raw {
        if w.message.contains(ocr::NO_TEXT) {
            continue;
        }
        let msg = if let Some(i) = w.message.find(ocr::NO_MODELS) {
            w.message[i + ocr::NO_MODELS.len()..].to_string()
        } else if w.message.contains(ocr::OVER_BUDGET) {
            format!(
                "Only the first {} images were read with OCR.",
                ocr::MAX_OCR_IMAGES
            )
        } else {
            w.message
        };
        if !out.contains(&msg) {
            out.push(msg);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn convert(rel: &str, format: Format) -> ConvertResult {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(rel);
        let bytes = std::fs::read(p).unwrap();
        NativeBackend
            .convert(&bytes, format, None, &ConvertOptions::default())
            .unwrap()
    }

    #[test]
    fn docx_has_headings_list_table() {
        let md = convert("docx/sample.docx", Format::Docx).markdown;
        assert!(md.contains("# Garden Club Handbook"), "{md}");
        assert!(md.contains("## Weekly Tasks"), "{md}");
        assert!(md.contains("Water the tomatoes"), "{md}");
        assert!(md.contains("| North | 12 |"), "{md}");
    }

    #[test]
    fn pptx_has_title_table_notes() {
        let md = convert("pptx/sample.pptx", Format::Pptx).markdown;
        assert!(md.contains("Solar System Basics"), "{md}");
        assert!(md.contains("| Earth | 1 |"), "{md}");
        assert!(md.contains("mention Pluto"), "{md}");
    }

    #[test]
    fn spreadsheets_have_tables() {
        for (rel, f) in [
            ("xlsx/sample.xlsx", Format::Xlsx),
            ("xls/sample.xls", Format::Xls),
        ] {
            let md = convert(rel, f).markdown;
            assert!(md.contains("Inventory"), "{rel}: {md}");
            assert!(md.contains("| Fruit | Price | Stock |"), "{rel}: {md}");
            assert!(md.contains("Banana"), "{rel}: {md}");
        }
    }

    #[test]
    fn text_formats_non_empty() {
        for (rel, f, needle) in [
            ("csv/sample.csv", Format::Csv, "| Apple |"),
            ("json/sample.json", Format::Json, "Chess"),
            ("html/sample.html", Format::Html, "# Pancakes"),
            ("txt/sample.txt", Format::Txt, "Plain notes."),
        ] {
            let r = convert(rel, f);
            assert_eq!(r.backend_used, "native");
            assert!(r.markdown.contains(needle), "{rel}: {}", r.markdown);
        }
    }

    #[test]
    fn direct_call_enforces_zip_limits() {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/docx/sample.docx");
        let bytes = std::fs::read(p).unwrap();
        let opts = ConvertOptions {
            max_zip_entries: 0,
            ..Default::default()
        };
        let r = NativeBackend.convert(&bytes, Format::Docx, None, &opts);
        assert!(
            matches!(r, Err(ConvertError::TooManyZipEntries { .. })),
            "{r:?}"
        );
    }

    #[test]
    fn pdf_and_image_are_native() {
        assert_eq!(
            convert("pdf/sample.pdf", Format::Pdf).backend_used,
            "native"
        );
        assert!(convert("png/sample.png", Format::Image)
            .markdown
            .starts_with("ImageSize:"));
    }

    #[test]
    fn docx_picture_gets_ocr_alt_text() {
        if crate::ocr::tests::test_engine().is_none() {
            return;
        }
        let md = convert("docx/poster.docx", Format::Docx).markdown;
        assert!(
            md.contains("![Scanned Notice The library opens at nine."),
            "{md}"
        );
    }

    #[test]
    fn office_warning_cleanup() {
        let w = |m: &str| anytomd::ConversionWarning {
            code: anytomd::WarningCode::SkippedElement,
            message: m.into(),
            location: None,
        };
        let out = office_warnings(vec![
            w(&format!("x: {}", ocr::NO_TEXT)),
            w(&format!("a: {}{}", ocr::NO_MODELS, ocr::MODELS_MISSING)),
            w(&format!("b: {}{}", ocr::NO_MODELS, ocr::MODELS_MISSING)),
            w(&format!("c: {}", ocr::OVER_BUDGET)),
            w(&format!("d: {}", ocr::OVER_BUDGET)),
            w("real problem"),
        ]);
        assert_eq!(
            out,
            [
                ocr::MODELS_MISSING.to_string(),
                "Only the first 300 images were read with OCR.".into(),
                "real problem".into()
            ]
        );
    }

    #[test]
    fn rejects_unknown() {
        let r = NativeBackend.convert(b"??", Format::Unknown, None, &ConvertOptions::default());
        assert!(matches!(r, Err(ConvertError::UnsupportedFormat { .. })));
    }
}
