//! Native PDF → Markdown using the pure-Rust `pdf_oxide` crate.

use std::panic::{catch_unwind, AssertUnwindSafe};

use crate::ConvertError;

/// Markdown and warnings for a PDF.
pub(crate) fn convert(data: &[u8]) -> Result<(String, Vec<String>), ConvertError> {
    let failed = |message: String| ConvertError::ConversionFailed {
        backend: "native",
        message,
    };
    // A malformed PDF must never take the app down: turn a parser panic into an error.
    let result = catch_unwind(AssertUnwindSafe(|| {
        let doc = pdf_oxide::PdfDocument::from_bytes(data.to_vec())?;
        let opts = pdf_oxide::converters::ConversionOptions {
            detect_headings: true,
            ..Default::default()
        };
        doc.to_markdown_all(&opts)
    }));
    let markdown = match result {
        Ok(Ok(md)) => md,
        Ok(Err(e)) => return Err(failed(e.to_string())),
        Err(_) => return Err(failed("the PDF reader crashed on this file".into())),
    };
    let mut warnings = Vec::new();
    if markdown.trim().is_empty() {
        warnings.push(
            "No text found. The PDF may be scanned images; text recognition (OCR) is not supported yet."
                .into(),
        );
    }
    Ok((markdown, warnings))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn fixture(rel: &str) -> Vec<u8> {
        std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures")
                .join(rel),
        )
        .unwrap()
    }

    #[test]
    fn report_has_headings_and_list() {
        let (md, warnings) = convert(&fixture("pdf/report.pdf")).unwrap();
        assert!(warnings.is_empty());
        assert!(md.contains("# Community Garden Report"), "{md}");
        assert!(md.contains("## Tasks"), "{md}");
        assert!(md.contains("- Water beds"), "{md}");
        assert!(md.contains("Page Two"), "{md}");
    }

    #[test]
    fn garbage_is_an_error_not_a_panic() {
        assert!(convert(b"%PDF-1.7\nnot really a pdf").is_err());
        assert!(convert(b"").is_err());
    }
}
