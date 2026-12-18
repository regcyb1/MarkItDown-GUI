//! Pure-Rust backend, a thin wrapper around the `anytomd` crate.

use crate::limits::validate;
use crate::{ConvertError, ConvertOptions, ConvertResult, Converter, Format};

/// Converts Office, CSV, JSON, HTML and text files without Python.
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
        !matches!(format, Format::Pdf | Format::Unknown)
    }

    fn convert(
        &self,
        input: &[u8],
        format: Format,
        _ext_hint: Option<&str>,
        opts: &ConvertOptions,
    ) -> Result<ConvertResult, ConvertError> {
        if !self.supports(format) {
            return Err(ConvertError::UnsupportedFormat { format, hint: None });
        }
        validate(input, format, opts)?;
        let options = anytomd::ConversionOptions {
            max_input_bytes: usize::try_from(opts.max_input_bytes).unwrap_or(usize::MAX),
            max_uncompressed_zip_bytes: usize::try_from(opts.max_unzipped_bytes)
                .unwrap_or(usize::MAX),
            ..Default::default()
        };
        let r = anytomd::convert_bytes(input, format.extension(), &options).map_err(|e| {
            ConvertError::ConversionFailed {
                backend: "native",
                message: e.to_string(),
            }
        })?;
        Ok(ConvertResult {
            markdown: r.markdown,
            title: r.title,
            format,
            backend_used: "native",
            warnings: r.warnings.into_iter().map(|w| w.message).collect(),
        })
    }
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
    fn rejects_pdf() {
        let r = NativeBackend.convert(b"%PDF-1.4", Format::Pdf, None, &ConvertOptions::default());
        assert!(matches!(r, Err(ConvertError::UnsupportedFormat { .. })));
    }
}
