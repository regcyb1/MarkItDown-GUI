//! Public value types: formats, options and results.

use std::fmt;

/// Extensions picked up when scanning folders (explicit files are always tried).
/// `.md` is left out so DocDrop never re-converts its own output.
pub const FOLDER_EXTENSIONS: &[&str] = &[
    "docx", "pptx", "xlsx", "xls", "csv", "json", "html", "htm", "txt", "pdf",
];

/// True if `path` has one of [`FOLDER_EXTENSIONS`] (case-insensitive).
///
/// ```
/// assert!(docdrop_core::has_folder_extension("a/B.DOCX".as_ref()));
/// assert!(!docdrop_core::has_folder_extension("notes.md".as_ref()));
/// ```
pub fn has_folder_extension(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| FOLDER_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// A document format DocDrop knows about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    /// Word (OOXML).
    Docx,
    /// PowerPoint (OOXML).
    Pptx,
    /// Excel (OOXML).
    Xlsx,
    /// Legacy Excel (BIFF/OLE).
    Xls,
    /// Comma-separated values.
    Csv,
    /// JSON.
    Json,
    /// HTML.
    Html,
    /// Plain text or Markdown.
    Txt,
    /// PDF.
    Pdf,
    /// Anything else; only the python backend may handle it.
    Unknown,
}

impl Format {
    /// Canonical file extension (without dot), used when a backend needs one.
    ///
    /// ```
    /// assert_eq!(docdrop_core::Format::Docx.extension(), "docx");
    /// ```
    pub fn extension(self) -> &'static str {
        match self {
            Format::Docx => "docx",
            Format::Pptx => "pptx",
            Format::Xlsx => "xlsx",
            Format::Xls => "xls",
            Format::Csv => "csv",
            Format::Json => "json",
            Format::Html => "html",
            Format::Txt => "txt",
            Format::Pdf => "pdf",
            Format::Unknown => "bin",
        }
    }

    /// True if Auto should use the native backend even when MarkItDown is
    /// installed. Only formats that pass the parity tests (SPEC §4) are listed;
    /// change this together with DECISIONS.md.
    pub fn native_default(self) -> bool {
        matches!(self, Format::Csv | Format::Html | Format::Txt)
    }

    /// True for formats stored as ZIP archives (need zip-bomb checks).
    pub fn is_zip(self) -> bool {
        matches!(self, Format::Docx | Format::Pptx | Format::Xlsx)
    }
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Format::Unknown => f.write_str("Unknown"),
            other => f.write_str(&other.extension().to_ascii_uppercase()),
        }
    }
}

/// Which backend to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackendChoice {
    /// Native when it supports the format, otherwise python.
    #[default]
    Auto,
    /// Pure-Rust conversion only.
    Native,
    /// Microsoft MarkItDown CLI only.
    Python,
}

/// Settings for one conversion.
///
/// ```
/// let opts = docdrop_core::ConvertOptions::default();
/// assert_eq!(opts.max_input_bytes, 100 * 1024 * 1024);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertOptions {
    /// Backend selection.
    pub backend: BackendChoice,
    /// Largest accepted input file. Default 100 MiB.
    pub max_input_bytes: u64,
    /// Largest total unpacked size for DOCX/PPTX/XLSX. Default 500 MiB.
    pub max_unzipped_bytes: u64,
    /// Most entries allowed in DOCX/PPTX/XLSX. Default 10 000.
    pub max_zip_entries: usize,
    /// Python backend timeout in seconds. Default 120.
    pub timeout_secs: u64,
}

impl Default for ConvertOptions {
    fn default() -> Self {
        Self {
            backend: BackendChoice::Auto,
            max_input_bytes: 100 * 1024 * 1024,
            max_unzipped_bytes: 500 * 1024 * 1024,
            max_zip_entries: 10_000,
            timeout_secs: 120,
        }
    }
}

/// Output of a successful conversion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertResult {
    /// The Markdown text.
    pub markdown: String,
    /// Document title, if the backend found one.
    pub title: Option<String>,
    /// Detected input format.
    pub format: Format,
    /// "native" or "python".
    pub backend_used: &'static str,
    /// Non-fatal problems found while converting.
    pub warnings: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults() {
        let o = ConvertOptions::default();
        assert_eq!(o.backend, BackendChoice::Auto);
        assert_eq!(o.max_input_bytes, 104_857_600);
        assert_eq!(o.max_unzipped_bytes, 524_288_000);
        assert_eq!(o.max_zip_entries, 10_000);
        assert_eq!(o.timeout_secs, 120);
    }

    #[test]
    fn format_display_and_zip() {
        assert_eq!(Format::Docx.to_string(), "DOCX");
        assert_eq!(Format::Unknown.to_string(), "Unknown");
        assert!(Format::Xlsx.is_zip());
        assert!(!Format::Xls.is_zip());
    }
}
