//! Text recognition (OCR): the pure-Rust `ocrs` engine (Latin script) by
//! default, or an installed Tesseract when the user picks OCR languages
//! (`ocr_lang`, e.g. `nep` or `hin+eng`).
//!
//! The ocrs model files are never downloaded at runtime: they ship next to the
//! program (or in the app bundle) and are fetched once by
//! `scripts/fetch_ocr_models.sh` during development.

use std::collections::HashMap;
use std::io::Cursor;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use image::{ImageReader, Limits, RgbImage};
use ocrs::{ImageSource, OcrEngine, OcrEngineParams};

use crate::ConvertOptions;

/// File name of the text detection model.
pub const DETECTION_MODEL: &str = "text-detection.onnx";
/// File name of the text recognition model.
pub const RECOGNITION_MODEL: &str = "text-recognition.onnx";

/// Images bigger than this are not OCR'd (keeps memory and time bounded).
pub(crate) const MAX_OCR_PIXELS: u64 = 40_000_000;
/// Images smaller than this on either side are icons/bullets: skipped.
const MIN_SIDE: u32 = 16;

/// Warning shown when OCR is on but the model files can't be found.
pub(crate) const MODELS_MISSING: &str = "Text in images was not read: OCR model files are missing \
     (run scripts/fetch_ocr_models.sh, or set DOCDROP_OCR_MODELS).";

/// Folder holding both model files, searched in this order: `explicit`,
/// `$DOCDROP_OCR_MODELS`, `models/` next to the program, the macOS app's
/// `Resources/models`, `../share/docdrop/models`, then this source checkout.
pub fn find_ocr_models(explicit: Option<&Path>) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = explicit.map(Path::to_path_buf).into_iter().collect();
    dirs.extend(std::env::var_os("DOCDROP_OCR_MODELS").map(PathBuf::from));
    if let Some(exe_dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    {
        dirs.push(exe_dir.join("models"));
        dirs.push(exe_dir.join("../Resources/models"));
        dirs.push(exe_dir.join("../share/docdrop/models"));
    }
    // Dev builds run from the repo; on other machines this path simply won't exist.
    dirs.push(PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../models"
    )));
    first_with_models(dirs)
}

fn first_with_models(dirs: Vec<PathBuf>) -> Option<PathBuf> {
    dirs.into_iter()
        .find(|d| d.join(DETECTION_MODEL).is_file() && d.join(RECOGNITION_MODEL).is_file())
}

/// An OCR engine ready to read images.
#[derive(Clone)]
pub(crate) enum Ocr {
    /// Built-in, pure Rust, Latin script.
    Ocrs(Arc<OcrEngine>),
    /// Installed `tesseract` program with these languages (e.g. `nep+eng`).
    Tesseract {
        exe: PathBuf,
        lang: String,
        timeout_secs: u64,
    },
}

impl Ocr {
    /// Recognised text, one line per text line. Tiny images give "".
    pub(crate) fn read(&self, img: &RgbImage) -> Result<String, String> {
        match self {
            Ocr::Ocrs(e) => read_text(e, img),
            Ocr::Tesseract {
                exe,
                lang,
                timeout_secs,
            } => tesseract(exe, lang, *timeout_secs, img),
        }
    }
}

/// The OCR engine for these options: `Ok(None)` when OCR is switched off,
/// `Err(warning)` when it is on but can't run (models or Tesseract missing).
pub(crate) fn engine(opts: &ConvertOptions) -> Result<Option<Ocr>, String> {
    if !opts.ocr {
        return Ok(None);
    }
    match opts.ocr_lang.as_deref().map(str::trim) {
        Some(lang) if !lang.is_empty() => {
            if !valid_lang(lang) {
                return Err(format!(
                    "OCR language \"{lang}\" is not valid: use Tesseract codes like nep, hin or nep+eng."
                ));
            }
            let exe = crate::converter::python::find_executable(Path::new("tesseract"))
                .ok_or_else(|| {
                    format!(
                        "Text in images was not read: OCR language \"{lang}\" needs Tesseract \
                     (macOS: brew install tesseract tesseract-lang)."
                    )
                })?;
            Ok(Some(Ocr::Tesseract {
                exe,
                lang: lang.to_string(),
                timeout_secs: opts.timeout_secs,
            }))
        }
        _ => ocrs_engine(opts).map(|e| Some(Ocr::Ocrs(e))),
    }
}

/// Tesseract language list: codes joined by `+` (letters, digits, `_`).
fn valid_lang(lang: &str) -> bool {
    lang.len() <= 64
        && lang.split('+').all(|code| {
            !code.is_empty() && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

/// Loads the ocrs models once per folder and shares the engine.
fn ocrs_engine(opts: &ConvertOptions) -> Result<Arc<OcrEngine>, String> {
    let dir = find_ocr_models(opts.ocr_models.as_deref()).ok_or(MODELS_MISSING)?;
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Arc<OcrEngine>>>> = OnceLock::new();
    let mut cache = CACHE
        .get_or_init(Default::default)
        .lock()
        .map_err(|_| "OCR engine is unavailable.".to_string())?;
    if let Some(e) = cache.get(&dir) {
        return Ok(e.clone());
    }
    let load = |name: &str| {
        rten::Model::load_file(dir.join(name))
            .map_err(|e| format!("Could not load OCR model {name}: {e}"))
    };
    let engine = OcrEngine::new(OcrEngineParams {
        detection_model: Some(load(DETECTION_MODEL)?),
        recognition_model: Some(load(RECOGNITION_MODEL)?),
        ..Default::default()
    })
    .map_err(|e| format!("Could not start OCR: {e}"))?;
    let engine = Arc::new(engine);
    cache.insert(dir, engine.clone());
    Ok(engine)
}

/// OCR one image with the `tesseract` program (PNG in a private temp dir).
fn tesseract(exe: &Path, lang: &str, timeout_secs: u64, img: &RgbImage) -> Result<String, String> {
    let (w, h) = img.dimensions();
    if w < MIN_SIDE || h < MIN_SIDE {
        return Ok(String::new());
    }
    if u64::from(w) * u64::from(h) > MAX_OCR_PIXELS {
        return Err(format!("image too large for OCR ({w}x{h})"));
    }
    let dir = tempfile::Builder::new()
        .prefix("docdrop-ocr-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let png = dir.path().join("page.png");
    img.save(&png).map_err(|e| e.to_string())?;
    let args = [
        png.as_os_str(),
        "stdout".as_ref(),
        "-l".as_ref(),
        lang.as_ref(),
    ];
    let out = crate::converter::python::run_program(exe, &args, timeout_secs).map_err(|e| {
        e.map_or_else(
            || "Tesseract could not be started".to_string(),
            |e| e.to_string(),
        )
    })?;
    if !out.success {
        let why = crate::converter::python::last_line(&out.stderr);
        return Err(format!(
            "Tesseract failed ({why}). Is the language pack for \"{lang}\" installed?"
        ));
    }
    Ok(clean_lines(&String::from_utf8_lossy(&out.stdout)))
}

/// Trim lines, drop empty and 1-character noise lines.
fn clean_lines(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|l| l.chars().count() > 1)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Recognised text, one line per text line. Tiny images give "".
pub(crate) fn read_text(engine: &OcrEngine, img: &RgbImage) -> Result<String, String> {
    let (w, h) = img.dimensions();
    if w < MIN_SIDE || h < MIN_SIDE {
        return Ok(String::new());
    }
    if u64::from(w) * u64::from(h) > MAX_OCR_PIXELS {
        return Err(format!("image too large for OCR ({w}x{h})"));
    }
    // A model/runtime bug must not take the app down.
    let run = catch_unwind(AssertUnwindSafe(|| -> Result<String, String> {
        let src =
            ImageSource::from_bytes(img.as_raw(), img.dimensions()).map_err(|e| e.to_string())?;
        let input = engine.prepare_input(src).map_err(|e| e.to_string())?;
        let words = engine.detect_words(&input).map_err(|e| e.to_string())?;
        let lines = engine.find_text_lines(&input, &words);
        let texts = engine
            .recognize_text(&input, &lines)
            .map_err(|e| e.to_string())?;
        let lines: Vec<String> = texts.iter().flatten().map(|l| l.to_string()).collect();
        Ok(clean_lines(&lines.join("\n")))
    }));
    run.unwrap_or_else(|_| Err("the OCR engine crashed on this image".into()))
}

/// Decode an encoded image (PNG, JPEG, …) with size limits, for OCR.
pub(crate) fn decode(bytes: &[u8]) -> Result<RgbImage, String> {
    let size = imagesize::blob_size(bytes).map_err(|e| e.to_string())?;
    if (size.width as u64) * (size.height as u64) > MAX_OCR_PIXELS {
        return Err(format!(
            "image too large for OCR ({}x{})",
            size.width, size.height
        ));
    }
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    Ok(reader.decode().map_err(|e| e.to_string())?.into_rgb8())
}

/// Most distinct images OCR'd per document (PDF pages or Office pictures).
pub(crate) const MAX_OCR_IMAGES: usize = 300;

/// Text of one picture (`None` = no text), or why it couldn't be read.
type OcrOutcome = Result<Option<String>, String>;

/// OCR for pictures inside DOCX/PPTX/XLSX: anytomd puts the text in the image's
/// alt text. anytomd calls this once per *placement*, so results are cached by
/// image bytes and at most [`MAX_OCR_IMAGES`] distinct images are read.
pub(crate) struct OcrDescriber {
    /// `Err` = OCR wanted but unavailable (reported once by the caller).
    engine: Result<Ocr, String>,
    done: Mutex<HashMap<(usize, u64), OcrOutcome>>,
}

/// Marker for "no text in this picture": those warnings are dropped, not shown.
pub(crate) const NO_TEXT: &str = "docdrop-ocr: no text";
/// Marker for "OCR unavailable"; the reason follows it. Collapsed into one warning.
pub(crate) const NO_MODELS: &str = "docdrop-ocr: unavailable: ";
/// Marker for "image budget used up". Collapsed into one warning.
pub(crate) const OVER_BUDGET: &str = "docdrop-ocr: over budget";

impl OcrDescriber {
    pub(crate) fn new(engine: Result<Ocr, String>) -> Self {
        Self {
            engine,
            done: Mutex::default(),
        }
    }

    fn text_for(&self, bytes: &[u8]) -> OcrOutcome {
        let engine = self
            .engine
            .as_ref()
            .map_err(|e| format!("{NO_MODELS}{e}"))?;
        let key = (bytes.len(), {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            bytes.hash(&mut h);
            h.finish()
        });
        let lock = || {
            self.done
                .lock()
                .map_err(|_| "OCR state poisoned".to_string())
        };
        if let Some(hit) = lock()?.get(&key) {
            return hit.clone();
        }
        if lock()?.len() >= MAX_OCR_IMAGES {
            return Err(OVER_BUDGET.into());
        }
        // Failures are remembered too, so each picture is decoded at most once.
        let result = decode(bytes)
            .and_then(|img| engine.read(&img))
            .map(|t| (!t.is_empty()).then(|| t.replace('\n', " ")));
        lock()?.insert(key, result.clone());
        result
    }
}

impl anytomd::ImageDescriber for OcrDescriber {
    fn describe(
        &self,
        bytes: &[u8],
        _mime: &str,
        _prompt: &str,
    ) -> Result<String, anytomd::ConvertError> {
        let fail = |reason: String| anytomd::ConvertError::MalformedDocument { reason };
        // Err keeps the document's own alt text instead of blanking it.
        self.text_for(bytes)
            .map_err(fail)?
            .ok_or_else(|| fail(NO_TEXT.into()))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The engine if models are installed; tests that need it skip otherwise.
    pub(crate) fn test_engine() -> Option<Arc<OcrEngine>> {
        let e = ocrs_engine(&ConvertOptions::default()).ok();
        if e.is_none() {
            eprintln!("skipping OCR test: models not installed (scripts/fetch_ocr_models.sh)");
        }
        e
    }

    #[test]
    fn model_search_and_off_switch() {
        let empty = tempfile::tempdir().unwrap();
        let full = tempfile::tempdir().unwrap();
        std::fs::write(full.path().join(DETECTION_MODEL), "x").unwrap();
        assert!(first_with_models(vec![empty.path().into()]).is_none());
        let found = first_with_models(vec![empty.path().into(), full.path().into()]);
        assert_eq!(found.as_deref(), None, "needs both files");
        std::fs::write(full.path().join(RECOGNITION_MODEL), "x").unwrap();
        let found = first_with_models(vec![empty.path().into(), full.path().into()]);
        assert_eq!(found.as_deref(), Some(full.path()));
        let off = ConvertOptions {
            ocr: false,
            ..Default::default()
        };
        assert!(engine(&off).unwrap().is_none());
    }

    #[test]
    fn tiny_and_huge_images() {
        let Some(e) = test_engine() else { return };
        assert_eq!(read_text(&e, &RgbImage::new(8, 8)).unwrap(), "");
        let err = decode(&huge_png_header()).unwrap_err();
        assert!(err.contains("too large"), "{err}");
    }

    /// A PNG header claiming 100000x100000 pixels (never decoded).
    fn huge_png_header() -> Vec<u8> {
        let mut v = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        v.extend(100_000u32.to_be_bytes());
        v.extend(100_000u32.to_be_bytes());
        v.extend([8, 2, 0, 0, 0, 0, 0, 0, 0]);
        v
    }

    #[test]
    fn describer_caches_and_caps_images() {
        let Some(e) = test_engine() else { return };
        let scan = std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/png/scan.png"),
        )
        .unwrap();
        let d = OcrDescriber::new(Ok(Ocr::Ocrs(e)));
        let first = d.text_for(&scan).unwrap().unwrap();
        assert!(first.starts_with("Scanned Notice"), "{first}");
        // Repeats are served from the cache (fast even 1000 times).
        let t = std::time::Instant::now();
        for _ in 0..1000 {
            assert_eq!(d.text_for(&scan).unwrap().as_deref(), Some(first.as_str()));
        }
        assert!(t.elapsed().as_secs() < 2);
        // Fill the budget; a new image is then refused, a cached one still served.
        d.done
            .lock()
            .unwrap()
            .extend((0..MAX_OCR_IMAGES).map(|i| ((0, i as u64), Ok(None))));
        let mut other = scan.clone();
        other.push(0);
        assert_eq!(d.text_for(&other).unwrap_err(), OVER_BUDGET);
        assert!(d.text_for(&scan).unwrap().is_some());
        let bad = OcrDescriber::new(d.engine.clone());
        assert!(bad.text_for(b"not an image").is_err());
        assert_eq!(bad.done.lock().unwrap().len(), 1, "failure cached");
        let off = OcrDescriber::new(Err("broken model".into()));
        assert_eq!(
            off.text_for(&scan).unwrap_err(),
            format!("{NO_MODELS}broken model")
        );
    }

    #[test]
    fn reads_scanned_text() {
        let Some(e) = test_engine() else { return };
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/png/scan.png");
        let text = read_text(&e, &decode(&std::fs::read(p).unwrap()).unwrap()).unwrap();
        assert!(text.contains("The library opens at nine."), "{text}");
    }

    #[test]
    fn ocr_language_validation() {
        assert!(valid_lang("nep"));
        assert!(valid_lang("hin+eng"));
        assert!(valid_lang("chi_sim"));
        for bad in ["", "+", "nep+", "-l", "../x", "a b", "nep;rm"] {
            assert!(!valid_lang(bad), "{bad}");
        }
        let o = ConvertOptions {
            ocr_lang: Some("-psm".into()),
            ..Default::default()
        };
        assert!(engine(&o).err().unwrap().contains("not valid"));
        let blank = ConvertOptions {
            ocr_lang: Some("  ".into()),
            ocr: false,
            ..Default::default()
        };
        assert!(engine(&blank).unwrap().is_none());
    }

    /// Tesseract engine for `lang` if installed with that language, else skip.
    pub(crate) fn tesseract_engine(lang: &str) -> Option<Ocr> {
        let o = ConvertOptions {
            ocr_lang: Some(lang.into()),
            ..Default::default()
        };
        let e = engine(&o).ok().flatten();
        if e.is_none() {
            eprintln!("skipping Tesseract test: not installed");
        }
        e
    }

    #[test]
    fn tesseract_reads_scan_and_reports_missing_language() {
        let Some(e) = tesseract_engine("eng") else {
            return;
        };
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/png/scan.png");
        let img = decode(&std::fs::read(p).unwrap()).unwrap();
        let text = e.read(&img).unwrap();
        assert!(text.contains("The library opens at nine."), "{text}");
        let Some(missing) = tesseract_engine("zzz") else {
            return;
        };
        let err = missing.read(&img).unwrap_err();
        assert!(err.contains("language pack"), "{err}");
    }
}
