//! Backend that runs Microsoft's MarkItDown CLI (`markitdown`) as a subprocess.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::{ConvertError, ConvertOptions, ConvertResult, Converter, Format};

/// Advice shown when MarkItDown is missing.
pub const INSTALL_HINT: &str =
    "Install Microsoft's MarkItDown with: pip install 'markitdown[all]' (then restart DocDrop).";

/// Calls `markitdown <file>`; no shell is involved.
#[derive(Debug, Clone)]
pub struct PythonBackend {
    program: OsString,
}

impl Default for PythonBackend {
    fn default() -> Self {
        Self {
            program: "markitdown".into(),
        }
    }
}

impl PythonBackend {
    /// Use a different executable (name on PATH or full path). Mainly for tests.
    pub fn with_program(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
        }
    }

    /// Full path of the executable, if it can be found.
    pub fn locate(&self) -> Option<PathBuf> {
        find_executable(Path::new(&self.program))
    }

    /// True when the executable is found.
    pub fn is_available(&self) -> bool {
        self.locate().is_some()
    }

    fn unavailable() -> ConvertError {
        ConvertError::BackendUnavailable {
            backend: "python",
            hint: INSTALL_HINT.into(),
        }
    }
}

impl Converter for PythonBackend {
    fn name(&self) -> &'static str {
        "python"
    }

    fn supports(&self, _format: Format) -> bool {
        true
    }

    fn convert(
        &self,
        input: &[u8],
        format: Format,
        ext_hint: Option<&str>,
        opts: &ConvertOptions,
    ) -> Result<ConvertResult, ConvertError> {
        let exe = self.locate().ok_or_else(Self::unavailable)?;
        let ext = match (format, ext_hint) {
            (Format::Unknown, Some(e)) => sanitize_ext(e),
            _ => format.extension().to_string(),
        };
        // Dedicated temp dir; removed (with the file) when `dir` drops.
        let dir = tempfile::Builder::new().prefix("docdrop-").tempdir()?;
        let path = dir.path().join(format!("input.{ext}"));
        std::fs::File::create(&path)?.write_all(input)?;

        let child = Command::new(exe)
            .arg(&path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|_| Self::unavailable())?;
        let out = wait_with_timeout(child, Duration::from_secs(opts.timeout_secs))?;
        if !out.success {
            return Err(ConvertError::ConversionFailed {
                backend: "python",
                message: last_line(&out.stderr),
            });
        }
        Ok(ConvertResult {
            markdown: String::from_utf8_lossy(&out.stdout).into_owned(),
            title: None,
            format,
            backend_used: "python",
            warnings: Vec::new(),
        })
    }
}

struct Output {
    success: bool,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Wait for `child`, killing it after `timeout`. Pipes are drained on threads
/// so a chatty child cannot deadlock on a full pipe.
fn wait_with_timeout(mut child: Child, timeout: Duration) -> Result<Output, ConvertError> {
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if start.elapsed() >= timeout {
            tracing::warn!("markitdown timed out after {:?}; killing", timeout);
            let _ = child.kill();
            let _ = child.wait();
            return Err(ConvertError::Timeout {
                secs: timeout.as_secs(),
            });
        }
        thread::sleep(Duration::from_millis(20));
    };
    Ok(Output {
        success: status.success(),
        stdout: join(stdout),
        stderr: join(stderr),
    })
}

fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> Option<JoinHandle<Vec<u8>>> {
    pipe.map(|mut p| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = p.read_to_end(&mut buf);
            buf
        })
    })
}

fn join(h: Option<JoinHandle<Vec<u8>>>) -> Vec<u8> {
    h.and_then(|h| h.join().ok()).unwrap_or_default()
}

fn last_line(stderr: &[u8]) -> String {
    let s = String::from_utf8_lossy(stderr);
    let line = s
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("unknown error");
    line.trim().chars().take(300).collect()
}

/// Keep only safe characters so the hint can't form a path.
fn sanitize_ext(ext: &str) -> String {
    let e: String = ext
        .trim_start_matches('.')
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(10)
        .collect();
    if e.is_empty() {
        "bin".into()
    } else {
        e.to_ascii_lowercase()
    }
}

fn find_executable(program: &Path) -> Option<PathBuf> {
    let candidates = |base: PathBuf| -> Vec<PathBuf> {
        let mut v = vec![base.clone()];
        if cfg!(windows) && base.extension().is_none() {
            for ext in ["exe", "cmd", "bat"] {
                v.push(base.with_extension(ext));
            }
        }
        v
    };
    if program.components().count() > 1 {
        return candidates(program.to_path_buf())
            .into_iter()
            .find(|p| p.is_file());
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .flat_map(|dir| candidates(dir.join(program)))
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_program_is_unavailable() {
        let b = PythonBackend::with_program("docdrop-no-such-program-xyz");
        assert!(!b.is_available());
        let r = b.convert(b"x", Format::Pdf, None, &ConvertOptions::default());
        match r {
            Err(ConvertError::BackendUnavailable { backend, hint }) => {
                assert_eq!(backend, "python");
                assert!(hint.contains("pip install"));
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn sanitizes_extension() {
        assert_eq!(sanitize_ext(".PNG"), "png");
        assert_eq!(sanitize_ext("../../etc"), "etc");
        assert_eq!(sanitize_ext("/"), "bin");
    }

    #[cfg(unix)]
    fn fake(script: &str) -> (tempfile::TempDir, PythonBackend) {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("fake-markitdown");
        std::fs::write(&p, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        (dir, PythonBackend::with_program(p))
    }

    #[cfg(unix)]
    #[test]
    fn timeout_kills_slow_command() {
        let (_d, b) = fake("sleep 30");
        let opts = ConvertOptions {
            timeout_secs: 1,
            ..Default::default()
        };
        let start = Instant::now();
        let r = b.convert(b"x", Format::Pdf, None, &opts);
        assert!(matches!(r, Err(ConvertError::Timeout { secs: 1 })), "{r:?}");
        assert!(start.elapsed() < Duration::from_secs(10));
    }

    #[cfg(unix)]
    #[test]
    fn passes_path_as_argument_and_reads_stdout() {
        // Echo the file back; proves the path arrives as one argument and the file is written.
        let (_d, b) = fake("printf '# From fake\\n'; cat \"$1\"; test $# -eq 1");
        let r = b.convert(
            b"body",
            Format::Unknown,
            Some("../x y"),
            &ConvertOptions::default(),
        );
        let r = r.unwrap();
        assert_eq!(r.markdown, "# From fake\nbody");
        assert_eq!(r.backend_used, "python");
    }

    #[cfg(unix)]
    #[test]
    fn nonzero_exit_reports_stderr() {
        let (_d, b) = fake("echo 'Traceback...' >&2; echo 'ValueError: bad file' >&2; exit 1");
        let r = b.convert(b"x", Format::Pdf, None, &ConvertOptions::default());
        match r {
            Err(ConvertError::ConversionFailed { message, .. }) => {
                assert_eq!(message, "ValueError: bad file")
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn real_markitdown_pdf_if_installed() {
        let b = PythonBackend::default();
        if !b.is_available() {
            eprintln!("skipping: markitdown not installed");
            return;
        }
        let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/pdf/sample.pdf");
        let r = b.convert(
            &std::fs::read(p).unwrap(),
            Format::Pdf,
            None,
            &ConvertOptions::default(),
        );
        assert!(r.unwrap().markdown.contains("Bicycle Maintenance"));
    }
}
