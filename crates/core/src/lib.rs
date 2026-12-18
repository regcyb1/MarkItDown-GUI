//! DocDrop core: convert documents to Markdown.
//!
//! ```no_run
//! use docdrop_core::{convert_file, ConvertOptions};
//! let r = convert_file("notes.docx".as_ref(), &ConvertOptions::default())?;
//! println!("{}", r.markdown);
//! # Ok::<(), docdrop_core::ConvertError>(())
//! ```

pub mod converter;
mod detect;
mod error;
mod limits;
mod ocr;
mod output;
mod router;
mod types;

use std::path::Path;

pub use converter::native::NativeBackend;
pub use converter::python::{PythonBackend, INSTALL_HINT};
pub use converter::Converter;
pub use detect::detect_format;
pub use error::ConvertError;
pub use ocr::{find_ocr_models, DETECTION_MODEL, RECOGNITION_MODEL};
pub use output::write_output;
pub use router::Router;
pub use types::{
    has_folder_extension, BackendChoice, ConvertOptions, ConvertResult, Format, CODE_EXTENSIONS,
    FOLDER_EXTENSIONS,
};

/// Convert a file on disk. The size limit is checked before the file is read.
pub fn convert_file(path: &Path, opts: &ConvertOptions) -> Result<ConvertResult, ConvertError> {
    limits::check_size(std::fs::metadata(path)?.len(), opts)?;
    let bytes = std::fs::read(path)?;
    let ext = path.extension().and_then(|e| e.to_str());
    convert_bytes(&bytes, ext, opts)
}

/// Convert in-memory bytes. `hint_ext` is the original extension, if known.
///
/// ```
/// use docdrop_core::{convert_bytes, ConvertOptions};
/// let r = convert_bytes(b"<h1>Hi</h1>", Some("html"), &ConvertOptions::default()).unwrap();
/// assert!(r.markdown.contains("# Hi"));
/// ```
pub fn convert_bytes(
    bytes: &[u8],
    hint_ext: Option<&str>,
    opts: &ConvertOptions,
) -> Result<ConvertResult, ConvertError> {
    Router::default().convert(bytes, hint_ext, opts)
}

/// True if Microsoft's MarkItDown CLI is on PATH.
pub fn python_backend_available() -> bool {
    PythonBackend::default().is_available()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convert_file_fixture_and_missing() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/docx/sample.docx");
        let native = ConvertOptions {
            backend: BackendChoice::Native,
            ..Default::default()
        };
        let r = convert_file(&p, &native).unwrap();
        assert_eq!((r.format, r.backend_used), (Format::Docx, "native"));
        let e = convert_file(Path::new("no/such/file.docx"), &ConvertOptions::default());
        assert!(matches!(e, Err(ConvertError::Io(_))));
    }

    #[test]
    fn convert_file_checks_size_first() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/docx/sample.docx");
        let o = ConvertOptions {
            max_input_bytes: 10,
            ..Default::default()
        };
        assert!(matches!(
            convert_file(&p, &o),
            Err(ConvertError::InputTooLarge { .. })
        ));
    }
}
