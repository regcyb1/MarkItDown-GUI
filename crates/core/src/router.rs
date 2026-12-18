//! Picks a backend for each conversion and applies the input limits.

use crate::converter::python::INSTALL_HINT;
use crate::{
    detect_format, BackendChoice, ConvertError, ConvertOptions, ConvertResult, Converter, Format,
    NativeBackend, PythonBackend,
};

/// Holds the two backends. [`crate::convert_bytes`] uses the default one.
#[derive(Debug, Clone, Default)]
pub struct Router {
    /// Pure-Rust backend.
    pub native: NativeBackend,
    /// MarkItDown CLI backend.
    pub python: PythonBackend,
}

/// Warning when forced MarkItDown returns nothing for a format the built-in converter reads.
pub const NO_TEXT_PYTHON: &str = "MarkItDown found no text. Use the Auto (built-in) converter: \
     it can also read scanned pages with OCR.";

impl Router {
    /// Detect, pick a backend and convert (backends enforce the input limits).
    pub fn convert(
        &self,
        bytes: &[u8],
        ext_hint: Option<&str>,
        opts: &ConvertOptions,
    ) -> Result<ConvertResult, ConvertError> {
        let format = detect_format(bytes, ext_hint);
        let backend = self.pick(format, opts.backend)?;
        tracing::debug!(%format, backend = backend.name(), "converting");
        let result = backend.convert(bytes, format, ext_hint, opts);
        // Auto rescue: if the Rust converter fails on a file, let MarkItDown try.
        let mut r = match result {
            Err(ConvertError::ConversionFailed {
                backend: "native",
                message,
            }) if opts.backend == BackendChoice::Auto && self.python.is_available() => {
                let mut r = self.python.convert(bytes, format, ext_hint, opts)?;
                r.warnings.push(format!(
                    "The built-in converter failed ({message}); MarkItDown was used instead."
                ));
                r
            }
            other => other?,
        };
        if r.markdown.trim().is_empty() {
            // Say why the output is blank, and how to do better when there's a way.
            if opts.backend == BackendChoice::Python && self.native.supports(format) {
                r.warnings.push(NO_TEXT_PYTHON.into());
            } else if r.warnings.is_empty() {
                r.warnings.push("No text found in this file.".into());
            }
        }
        Ok(r)
    }

    fn pick(&self, format: Format, choice: BackendChoice) -> Result<&dyn Converter, ConvertError> {
        let native_ok = self.native.supports(format);
        match choice {
            BackendChoice::Native if native_ok => Ok(&self.native),
            BackendChoice::Native => Err(ConvertError::UnsupportedFormat {
                format,
                hint: Some(
                    "The native converter can't read this type; try the Auto or Python backend"
                        .into(),
                ),
            }),
            // Rust first: Python is only for formats the native backend can't read.
            BackendChoice::Auto if native_ok => Ok(&self.native),
            _ if self.python.is_available() => Ok(&self.python),
            BackendChoice::Python => Err(ConvertError::BackendUnavailable {
                backend: "python",
                hint: INSTALL_HINT.into(),
            }),
            BackendChoice::Auto => Err(ConvertError::UnsupportedFormat {
                format,
                hint: Some(format!("To convert them, {}", lower_first(INSTALL_HINT))),
            }),
        }
    }
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_lowercase().chain(c).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CSV: &[u8] = b"a,b\n1,2\n";
    const PDF: &[u8] = b"%PDF-1.4 fake";
    const AUDIO: &[u8] = b"ID3audio";

    fn router(python_program: &str) -> Router {
        Router {
            python: PythonBackend::with_program(python_program),
            ..Default::default()
        }
    }

    fn opts(backend: BackendChoice) -> ConvertOptions {
        ConvertOptions {
            backend,
            ..Default::default()
        }
    }

    const HTML: &[u8] = b"<h1>Hi</h1>";

    #[test]
    fn auto_uses_native_without_python() {
        let r = router("no-such-xyz").convert(HTML, Some("html"), &opts(BackendChoice::Auto));
        assert_eq!(r.unwrap().backend_used, "native");
        let xlsx = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/xlsx/sample.xlsx"),
        )
        .unwrap();
        let r = router("no-such-xyz").convert(&xlsx, Some("xlsx"), &opts(BackendChoice::Auto));
        assert_eq!(r.unwrap().backend_used, "native");
    }

    #[test]
    fn auto_unknown_without_python_explains_install() {
        let e = router("no-such-xyz")
            .convert(AUDIO, Some("mp3"), &opts(BackendChoice::Auto))
            .unwrap_err();
        assert!(matches!(
            e,
            ConvertError::UnsupportedFormat {
                format: Format::Unknown,
                ..
            }
        ));
        assert!(
            e.to_string().contains("pip install 'markitdown[all]'"),
            "{e}"
        );
    }

    #[test]
    fn auto_broken_pdf_without_python_reports_native_error() {
        let e = router("no-such-xyz")
            .convert(PDF, Some("pdf"), &opts(BackendChoice::Auto))
            .unwrap_err();
        assert!(
            matches!(
                e,
                ConvertError::ConversionFailed {
                    backend: "native",
                    ..
                }
            ),
            "{e:?}"
        );
    }

    #[test]
    fn native_refuses_unknown() {
        let e = router("no-such-xyz")
            .convert(AUDIO, Some("mp3"), &opts(BackendChoice::Native))
            .unwrap_err();
        assert!(e.to_string().contains("Auto or Python"), "{e}");
    }

    #[test]
    fn python_choice_without_python_is_unavailable() {
        let e = router("no-such-xyz")
            .convert(CSV, Some("csv"), &opts(BackendChoice::Python))
            .unwrap_err();
        assert!(matches!(
            e,
            ConvertError::BackendUnavailable {
                backend: "python",
                ..
            }
        ));
    }

    #[cfg(unix)]
    #[test]
    fn python_paths_with_fake_markitdown() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("fake");
        std::fs::write(&p, "#!/bin/sh\necho fake-python\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        let r = router(p.to_str().unwrap());
        // Forced python, even for a native format.
        let out = r
            .convert(CSV, Some("csv"), &opts(BackendChoice::Python))
            .unwrap();
        assert_eq!(out.backend_used, "python");
        // Auto falls back to python for PDF.
        let out = r
            .convert(PDF, Some("pdf"), &opts(BackendChoice::Auto))
            .unwrap();
        assert_eq!((out.backend_used, out.format), ("python", Format::Pdf));
    }

    #[cfg(unix)]
    #[test]
    fn blank_python_output_gets_a_hint() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("fake");
        std::fs::write(&p, "#!/bin/sh\necho\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        let out = router(p.to_str().unwrap())
            .convert(CSV, Some("csv"), &opts(BackendChoice::Python))
            .unwrap();
        assert_eq!(out.warnings, [NO_TEXT_PYTHON]);
        // Under Auto (rescue of a broken PDF) the hint would be wrong: no "use Auto".
        let out = router(p.to_str().unwrap())
            .convert(PDF, Some("pdf"), &opts(BackendChoice::Auto))
            .unwrap();
        assert_eq!(out.backend_used, "python");
        assert!(
            !out.warnings.iter().any(|w| w == NO_TEXT_PYTHON),
            "{:?}",
            out.warnings
        );
    }

    #[cfg(unix)]
    #[test]
    fn prefixed_docx_through_python_is_still_zip_checked() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("fake");
        std::fs::write(&p, "#!/bin/sh\necho converted\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/docx/sample.docx");
        let mut data = b"PREAMBLE".to_vec();
        data.extend(std::fs::read(fixture).unwrap());
        let o = ConvertOptions {
            max_unzipped_bytes: 1,
            ..opts(BackendChoice::Python)
        };
        let e = router(p.to_str().unwrap())
            .convert(&data, Some("docx"), &o)
            .unwrap_err();
        assert!(matches!(e, ConvertError::ZipTooLarge { .. }), "{e:?}");
    }

    #[test]
    fn limits_apply_before_conversion() {
        let o = ConvertOptions {
            max_input_bytes: 3,
            ..Default::default()
        };
        let e = Router::default().convert(CSV, Some("csv"), &o).unwrap_err();
        assert!(matches!(e, ConvertError::InputTooLarge { .. }));
    }
}
