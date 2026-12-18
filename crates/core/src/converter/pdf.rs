//! Native PDF → Markdown using the pure-Rust `pdf_oxide` crate, plus OCR of
//! the pictures on each page (scanned pages, screenshots, photos of text).

use std::panic::{catch_unwind, AssertUnwindSafe};

use ocrs::OcrEngine;
use pdf_oxide::PdfDocument;

use crate::{ocr, ConvertError, ConvertOptions};

/// Most page images OCR'd per document; keeps huge scans bounded.
const MAX_OCR_IMAGES: usize = 300;
/// Pages are joined like `pdf_oxide`'s own multi-page output.
const PAGE_BREAK: &str = "\n\n---\n\n";

/// Markdown and warnings for a PDF.
pub(crate) fn convert(
    data: &[u8],
    opts: &ConvertOptions,
) -> Result<(String, Vec<String>), ConvertError> {
    let failed = |message: String| ConvertError::ConversionFailed {
        backend: "native",
        message,
    };
    let (engine, ocr_problem) = match ocr::engine(opts) {
        Ok(e) => (e, None),
        Err(w) => (None, Some(w)),
    };
    // A malformed PDF must never take the app down: turn a parser panic into an error.
    let (markdown, mut warnings) =
        match catch_unwind(AssertUnwindSafe(|| pages(data, engine.as_deref()))) {
            Ok(Ok(r)) => r,
            Ok(Err(e)) => return Err(failed(e)),
            Err(_) => return Err(failed("the PDF reader crashed on this file".into())),
        };
    if markdown.trim().is_empty() {
        warnings.push(match (&engine, ocr_problem) {
            (Some(_), _) => "No text found, even with OCR.".into(),
            (None, Some(problem)) => format!("No text found. The PDF may be scanned. {problem}"),
            (None, None) => "No text found. The PDF may be scanned; turn on OCR to read it.".into(),
        });
    }
    Ok((markdown, warnings))
}

fn pages(data: &[u8], engine: Option<&OcrEngine>) -> Result<(String, Vec<String>), String> {
    let doc = PdfDocument::from_bytes(data.to_vec()).map_err(|e| e.to_string())?;
    let opts = pdf_oxide::converters::ConversionOptions {
        detect_headings: true,
        ..Default::default()
    };
    let count = doc.page_count().map_err(|e| e.to_string())?;
    let (mut out, mut warnings, mut budget) = (Vec::new(), Vec::new(), MAX_OCR_IMAGES);
    for p in 0..count {
        let mut page = doc
            .to_markdown(p, &opts)
            .map_err(|e| e.to_string())?
            .trim()
            .to_string();
        if let Some(engine) = engine {
            for text in image_texts(&doc, p, engine, &mut budget, &mut warnings) {
                if page.is_empty() {
                    page = text; // scanned page: the picture *is* the content
                } else {
                    page.push_str(&format!("\n\n**Text in image:**\n\n{text}"));
                }
            }
        }
        out.push(page);
    }
    if budget == 0 {
        warnings.push(format!(
            "Only the first {MAX_OCR_IMAGES} images were read with OCR."
        ));
    }
    Ok((out.join(PAGE_BREAK), warnings))
}

/// OCR text of each picture on page `p` that contains any.
fn image_texts(
    doc: &PdfDocument,
    p: usize,
    engine: &OcrEngine,
    budget: &mut usize,
    warnings: &mut Vec<String>,
) -> Vec<String> {
    let images = match doc.extract_images(p) {
        Ok(images) => images,
        Err(e) => {
            warnings.push(format!("Page {}: could not read images ({e}).", p + 1));
            return Vec::new();
        }
    };
    let mut texts = Vec::new();
    for img in images {
        if *budget == 0 {
            break;
        }
        if u64::from(img.width()) * u64::from(img.height()) > ocr::MAX_OCR_PIXELS {
            warnings.push(format!(
                "Page {}: an image was too large to read with OCR.",
                p + 1
            ));
            continue;
        }
        *budget -= 1;
        let rgb = match img.to_dynamic_image() {
            Ok(i) => i.into_rgb8(),
            Err(e) => {
                warnings.push(format!("Page {}: could not decode an image ({e}).", p + 1));
                continue;
            }
        };
        match ocr::read_text(engine, &rgb) {
            Ok(t) if !t.is_empty() => texts.push(t),
            Ok(_) => {}
            Err(e) => warnings.push(format!("Page {}: OCR failed ({e}).", p + 1)),
        }
    }
    texts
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

    fn no_ocr() -> ConvertOptions {
        ConvertOptions {
            ocr: false,
            ..Default::default()
        }
    }

    #[test]
    fn report_has_headings_and_list() {
        let (md, warnings) = convert(&fixture("pdf/report.pdf"), &no_ocr()).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(md.contains("# Community Garden Report"), "{md}");
        assert!(md.contains("## Tasks"), "{md}");
        assert!(md.contains("- Water beds"), "{md}");
        assert!(md.contains(PAGE_BREAK), "{md}");
        assert!(md.contains("Page Two"), "{md}");
    }

    #[test]
    fn garbage_is_an_error_not_a_panic() {
        assert!(convert(b"%PDF-1.7\nnot really a pdf", &no_ocr()).is_err());
        assert!(convert(b"", &no_ocr()).is_err());
    }

    #[test]
    fn scanned_pdf_without_ocr_warns() {
        let (md, warnings) = convert(&fixture("pdf/scanned.pdf"), &no_ocr()).unwrap();
        assert!(md.trim().is_empty(), "{md}");
        assert!(warnings[0].contains("may be scanned"), "{warnings:?}");
    }

    #[test]
    fn scanned_and_mixed_pdfs_with_ocr() {
        if crate::ocr::tests::test_engine().is_none() {
            return;
        }
        let opts = ConvertOptions::default();
        let (md, w) = convert(&fixture("pdf/scanned.pdf"), &opts).unwrap();
        assert!(w.is_empty(), "{w:?}");
        assert!(
            md.starts_with("Scanned Notice\nThe library opens at nine."),
            "{md}"
        );
        let (md, _) = convert(&fixture("pdf/mixed.pdf"), &opts).unwrap();
        assert!(md.contains("Real text heading line"), "{md}");
        assert!(md.contains("**Text in image:**\n\nScanned Notice"), "{md}");
    }
}
