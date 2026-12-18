//! Native PDF → Markdown using the pure-Rust `pdf_oxide` crate, plus OCR:
//! a page with no usable text (scanned, or fonts without a character map) is
//! drawn as an image and read whole; on other pages the pictures are read.

use std::panic::{catch_unwind, AssertUnwindSafe};

use pdf_oxide::rendering::{render_page, ImageFormat, RenderOptions};
use pdf_oxide::PdfDocument;

use crate::ocr::{self, Ocr};
use crate::{ConvertError, ConvertOptions};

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
    let (markdown, mut warnings, needed) =
        match catch_unwind(AssertUnwindSafe(|| pages(data, engine.as_ref()))) {
            Ok(Ok(r)) => r,
            Ok(Err(e)) => return Err(failed(e)),
            Err(_) => return Err(failed("the PDF reader crashed on this file".into())),
        };
    if markdown.trim().is_empty() {
        warnings.push(match (&engine, &ocr_problem) {
            (Some(_), _) => "No text found, even with OCR.".into(),
            (None, Some(problem)) => format!("No text found. The PDF may be scanned. {problem}"),
            (None, None) => "No text found. The PDF may be scanned; turn on OCR to read it.".into(),
        });
    } else if needed > 0 && engine.is_none() {
        // Some pages had no usable text and could not be OCR'd: say why.
        warnings.push(match ocr_problem {
            Some(problem) => format!("{needed} page(s) without text were not read. {problem}"),
            None => format!("{needed} page(s) have no text; turn on OCR to read them."),
        });
    }
    let mut seen = std::collections::HashSet::new();
    warnings.retain(|w| seen.insert(w.clone())); // one line per distinct problem
    Ok((markdown, warnings))
}

/// Markdown, warnings, and how many pages needed whole-page OCR.
fn pages(data: &[u8], engine: Option<&Ocr>) -> Result<(String, Vec<String>, usize), String> {
    let doc = PdfDocument::from_bytes(data.to_vec()).map_err(|e| e.to_string())?;
    let opts = pdf_oxide::converters::ConversionOptions {
        detect_headings: true,
        // pdf_oxide's default today; pinned so an upgrade can't silently drop tables.
        extract_tables: true,
        ..Default::default()
    };
    let count = doc.page_count().map_err(|e| e.to_string())?;
    let (mut out, mut warnings, mut budget) = (Vec::new(), Vec::new(), ocr::MAX_OCR_IMAGES);
    let (mut unreadable, mut needed) = (0, 0);
    // Pages are drawn here, in order, and read by OCR workers in parallel.
    let read = |img: image::RgbImage| engine.map_or(Ok(String::new()), |e| e.read(&img));
    let (result, page_ocr) = with_workers(ocr_workers(), read, |submit| {
        for p in 0..count {
            let mut page = doc
                .to_markdown(p, &opts)
                .map_err(|e| e.to_string())?
                .trim()
                .to_string();
            needed += usize::from(needs_page_ocr(&page));
            match engine {
                Some(_) if needs_page_ocr(&page) && budget > 0 => {
                    budget -= 1;
                    submit(p, render(&doc, p));
                }
                Some(engine) => {
                    for text in image_texts(&doc, p, engine, &mut budget, &mut warnings) {
                        if page.is_empty() {
                            page = text; // scanned page: the picture *is* the content
                        } else {
                            page.push_str(&format!("\n\n**Text in image:**\n\n{text}"));
                        }
                    }
                }
                None => {}
            }
            out.push(page);
        }
        Ok::<(), String>(())
    });
    result?;
    // Same OCR error on many pages → one warning listing the pages.
    let mut ocr_errors: Vec<(String, Vec<usize>)> = Vec::new();
    for (p, result) in page_ocr {
        match result {
            Ok(t) if !t.is_empty() => out[p] = t,
            Ok(_) => {}
            Err(e) => match ocr_errors.iter_mut().find(|(m, _)| *m == e) {
                Some((_, pages)) => pages.push(p + 1),
                None => ocr_errors.push((e, vec![p + 1])),
            },
        }
    }
    // Junk from the PDF's fonts, or from OCR of a script it can't read.
    for page in &mut out {
        if is_junk(page) {
            unreadable += 1;
            page.clear(); // `????` helps nobody
        }
    }
    for (e, pages) in ocr_errors {
        let list: Vec<String> = pages.iter().take(10).map(usize::to_string).collect();
        let more = if pages.len() > 10 { ", …" } else { "" };
        warnings.push(format!(
            "OCR failed on page(s) {}{more}: {e}",
            list.join(", ")
        ));
    }
    if unreadable > 0 {
        warnings.push(format!(
            "{unreadable} page(s) had unreadable text (fonts without a character map, or a \
             script the built-in OCR can't read). For non-Latin scripts set an OCR language, \
             e.g. nep or hin (needs Tesseract)."
        ));
    }
    if budget == 0 {
        warnings.push(format!(
            "Only the first {} images were read with OCR.",
            ocr::MAX_OCR_IMAGES
        ));
    }
    // Blank pages are left out, so an all-blank PDF gives "" (not page breaks).
    out.retain(|p| !p.is_empty());
    let markdown = out.join(PAGE_BREAK);
    Ok((markdown, warnings, needed))
}

/// Visible characters, ignoring Markdown punctuation.
fn content_chars(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '#' | '-' | '*' | '|' | '>' | '_'))
}

/// Mostly replacement marks: the PDF's fonts don't say which letters they draw.
/// `?` counts only in runs of 3+, so real questions ("Q? A?") are not junk.
fn is_junk(text: &str) -> bool {
    let (mut n, mut bad, mut run) = (0usize, 0usize, 0usize);
    let end_run = |run: &mut usize, bad: &mut usize| {
        if *run >= 3 {
            *bad += *run;
        }
        *run = 0;
    };
    for c in content_chars(text) {
        n += 1;
        if c == '?' {
            run += 1;
            continue;
        }
        end_run(&mut run, &mut bad);
        if matches!(c, '\u{FFFD}' | '\u{E000}'..='\u{F8FF}') || c.is_control() {
            bad += 1;
        }
    }
    end_run(&mut run, &mut bad);
    bad >= 8 && bad * 4 > n
}

/// Read the whole page with OCR: no text at all, or junk text. Short real
/// pages keep their own text (their pictures are still read).
fn needs_page_ocr(text: &str) -> bool {
    content_chars(text).next().is_none() || is_junk(text)
}

/// Job outputs by job number.
type Numbered = Vec<(usize, Result<String, String>)>;

/// Run `body`, which submits numbered jobs, while `workers` threads apply
/// `work` to them. Returns body's result and every job's output sorted by
/// number. A job that panics yields an error instead of killing its worker,
/// so the bounded queue (at most `workers` waiting jobs) can never jam.
fn with_workers<J: Send, B>(
    workers: usize,
    work: impl Fn(J) -> Result<String, String> + Sync,
    body: impl FnOnce(&mut dyn FnMut(usize, Result<J, String>)) -> B,
) -> (B, Numbered) {
    let workers = workers.max(1);
    let (jobs, job_rx) = std::sync::mpsc::sync_channel::<(usize, J)>(workers);
    let (done_tx, done) = std::sync::mpsc::channel();
    let job_rx = std::sync::Mutex::new(job_rx);
    let mut results = Vec::new();
    let out = std::thread::scope(|s| {
        for _ in 0..workers {
            let (job_rx, done_tx, work) = (&job_rx, done_tx.clone(), &work);
            s.spawn(move || loop {
                let job = job_rx.lock().ok().and_then(|rx| rx.recv().ok());
                let Some((n, job)) = job else { break };
                let r = catch_unwind(AssertUnwindSafe(|| work(job)))
                    .unwrap_or_else(|_| Err("OCR crashed on this page".into()));
                if done_tx.send((n, r)).is_err() {
                    break;
                }
            });
        }
        drop(done_tx);
        let mut submit = |n: usize, job: Result<J, String>| match job {
            Ok(j) => {
                if let Err(std::sync::mpsc::SendError((n, _))) = jobs.send((n, j)) {
                    results.push((n, Err("OCR stopped unexpectedly".into())));
                }
            }
            Err(e) => results.push((n, Err(e))),
        };
        let out = body(&mut submit);
        drop(jobs); // workers finish the queue, then stop
        results.extend(done.iter());
        out
    });
    results.sort_by_key(|(n, _)| *n);
    (out, results)
}

/// Pages read by OCR at once. The OCR engine already uses several cores per
/// page, so a few pages in parallel fill the rest (measured ≈1.8× on 10 cores).
fn ocr_workers() -> usize {
    std::thread::available_parallelism().map_or(1, |n| (n.get() / 4).clamp(1, 3))
}

/// Draw page `p` for OCR.
fn render(doc: &PdfDocument, p: usize) -> Result<image::RgbImage, String> {
    let mut opts = RenderOptions::with_dpi(200); // pixel budget capped by pdf_oxide (16 MP)
    opts.format = ImageFormat::RawRgba8;
    let img = render_page(doc, p, &opts).map_err(|e| e.to_string())?;
    let rgba = image::RgbaImage::from_raw(img.width, img.height, img.data)
        .ok_or("page image has the wrong size")?;
    Ok(image::DynamicImage::ImageRgba8(rgba).into_rgb8())
}

/// OCR text of each picture on page `p` that contains any.
fn image_texts(
    doc: &PdfDocument,
    p: usize,
    engine: &Ocr,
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
        match engine.read(&rgb) {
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
    fn ruled_table_becomes_markdown_table() {
        let (md, _) = convert(&fixture("pdf/tables.pdf"), &no_ocr()).unwrap();
        assert!(md.contains("Harvest Table"), "{md}");
        assert!(
            md.contains("| Crop | Rows | Yield (kg) |\n|---|---|---|\n| Beans | 3 | 12.5 |"),
            "{md}"
        );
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

    #[test]
    fn parallel_page_ocr_keeps_page_order() {
        if crate::ocr::tests::test_engine().is_none() {
            return;
        }
        let (md, w) = convert(
            &fixture("pdf/scanned_pages.pdf"),
            &ConvertOptions::default(),
        )
        .unwrap();
        assert!(w.is_empty(), "{w:?}");
        let at = |word: &str| {
            md.find(word)
                .unwrap_or_else(|| panic!("{word} missing: {md}"))
        };
        assert!(
            at("Alpha") < at("Bravo") && at("Bravo") < at("Charlie") && at("Charlie") < at("Delta"),
            "{md}"
        );
        assert_eq!(md.matches(PAGE_BREAK).count(), 3, "{md}");
    }

    #[test]
    fn worker_pool_keeps_order_and_survives_panics() {
        // Later jobs finish first; job 3 panics; job 5 fails before submission.
        let work = |n: usize| -> Result<String, String> {
            std::thread::sleep(std::time::Duration::from_millis(30 - 3 * n as u64));
            if n == 3 {
                panic!("boom");
            }
            Ok(format!("page {n}"))
        };
        let (body, results) = with_workers(3, work, |submit| {
            for n in 0..10 {
                submit(
                    n,
                    if n == 5 {
                        Err("draw failed".into())
                    } else {
                        Ok(n)
                    },
                );
            }
            "done"
        });
        assert_eq!(body, "done");
        let got: Vec<String> = results
            .iter()
            .map(|(n, r)| format!("{n}:{}", r.clone().unwrap_or_else(|e| e)))
            .collect();
        let want: Vec<String> = (0..10)
            .map(|n| match n {
                3 => "3:OCR crashed on this page".to_string(),
                5 => "5:draw failed".to_string(),
                n => format!("{n}:page {n}"),
            })
            .collect();
        assert_eq!(got, want);
        // Every worker panicking must not hang the producer.
        let (_, all) = with_workers(
            1,
            |_: usize| -> Result<String, String> { panic!("x") },
            |submit| {
                for n in 0..20 {
                    submit(n, Ok(n));
                }
            },
        );
        assert_eq!(all.len(), 20);
    }

    #[test]
    fn junk_detection() {
        assert!(is_junk("???? ?? ??????? ab"));
        assert!(is_junk(&"\u{FFFD}".repeat(9)));
        assert!(!is_junk("# Real heading\n\nWhat? Yes."));
        assert!(!is_junk("Q? A?"));
        assert!(!is_junk("???"), "too few to judge");
        assert!(!is_junk(""));
        assert!(needs_page_ocr(""));
        assert!(needs_page_ocr("---"));
        assert!(
            !needs_page_ocr("# Appendix A"),
            "short real page keeps its text"
        );
        assert!(needs_page_ocr("??????????????????????????"));
    }

    #[test]
    fn multi_page_blank_pdf_reports_ocr_problem() {
        // Two image-only pages; OCR asked for with an invalid language.
        let two = two_scanned_pages();
        let o = ConvertOptions {
            ocr_lang: Some("bad;x".into()),
            ..Default::default()
        };
        let (md, w) = convert(&two, &o).unwrap();
        assert_eq!(md, "", "blank pages must not become page breaks");
        assert!(w.iter().any(|w| w.contains("not valid")), "{w:?}");
        if crate::ocr::tests::tesseract_engine("eng").is_some() {
            let zzz = ConvertOptions {
                ocr_lang: Some("zzz".into()),
                ..Default::default()
            };
            let (_, w) = convert(&two, &zzz).unwrap();
            let fails: Vec<_> = w.iter().filter(|w| w.contains("OCR failed")).collect();
            assert_eq!(fails.len(), 1, "{w:?}");
            assert!(fails[0].contains("page(s) 1, 2:"), "{w:?}");
        }
        let (md, w) = convert(&two, &no_ocr()).unwrap();
        assert_eq!(md, "");
        assert_eq!(w.len(), 1, "{w:?}");
    }

    /// Two image-only pages (scripts/make_fixtures.py).
    fn two_scanned_pages() -> Vec<u8> {
        fixture("pdf/scanned2.pdf")
    }

    #[test]
    fn tesseract_reads_scanned_pdf_page() {
        let Some(e) = crate::ocr::tests::tesseract_engine("eng") else {
            return;
        };
        let doc = PdfDocument::from_bytes(fixture("pdf/scanned.pdf")).unwrap();
        let text = e.read(&render(&doc, 0).unwrap()).unwrap();
        assert!(text.contains("The library opens at nine."), "{text}");
    }
}
