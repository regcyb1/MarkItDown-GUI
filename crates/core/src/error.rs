//! Error type for all conversions.

use crate::Format;

/// Everything that can go wrong while converting. Messages are written for end users.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ConvertError {
    /// Input is bigger than [`crate::ConvertOptions::max_input_bytes`].
    #[error("The file is too large ({size} bytes). The limit is {limit} bytes.")]
    InputTooLarge {
        /// Actual size in bytes.
        size: u64,
        /// Configured limit in bytes.
        limit: u64,
    },
    /// A ZIP-based document unpacks to more than the allowed size (possible zip bomb).
    #[error("The file unpacks to more than {limit} bytes, so it was refused (possible zip bomb).")]
    ZipTooLarge {
        /// Configured limit in bytes.
        limit: u64,
    },
    /// A ZIP-based document has too many entries (possible zip bomb).
    #[error("The file contains {count} parts; the limit is {limit}, so it was refused.")]
    TooManyZipEntries {
        /// Number of entries in the archive.
        count: usize,
        /// Configured limit.
        limit: usize,
    },
    /// No available backend can convert this format.
    #[error("{format} files are not supported{}.", hint_suffix(.hint))]
    UnsupportedFormat {
        /// Detected format.
        format: Format,
        /// Optional advice for the user.
        hint: Option<String>,
    },
    /// The requested backend is not installed or cannot run.
    #[error("The {backend} converter is not available. {hint}")]
    BackendUnavailable {
        /// Backend name ("native" or "python").
        backend: &'static str,
        /// How to fix it.
        hint: String,
    },
    /// The conversion ran past [`crate::ConvertOptions::timeout_secs`] and was stopped.
    #[error("The conversion took longer than {secs} seconds and was stopped.")]
    Timeout {
        /// Timeout that was hit.
        secs: u64,
    },
    /// The backend ran but reported a failure.
    #[error("The {backend} converter could not convert this file: {message}")]
    ConversionFailed {
        /// Backend name.
        backend: &'static str,
        /// Short reason.
        message: String,
    },
    /// The file is damaged or not what its type claims.
    #[error("The file looks damaged or is not a valid document ({0}).")]
    InvalidDocument(String),
    /// The output path is the input file (or a link to it).
    #[error("Refusing to overwrite the original file.")]
    WouldOverwriteInput,
    /// Reading or writing a file failed.
    #[error("Could not read or write a file: {0}")]
    Io(#[from] std::io::Error),
}

fn hint_suffix(hint: &Option<String>) -> String {
    hint.as_ref().map(|h| format!(". {h}")).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_friendly() {
        let e = ConvertError::InputTooLarge {
            size: 200,
            limit: 100,
        };
        assert_eq!(
            e.to_string(),
            "The file is too large (200 bytes). The limit is 100 bytes."
        );
        let e = ConvertError::UnsupportedFormat {
            format: Format::Pdf,
            hint: None,
        };
        assert_eq!(e.to_string(), "PDF files are not supported.");
        let e = ConvertError::UnsupportedFormat {
            format: Format::Pdf,
            hint: Some("Install MarkItDown".into()),
        };
        assert_eq!(
            e.to_string(),
            "PDF files are not supported. Install MarkItDown."
        );
        let e = ConvertError::Timeout { secs: 5 };
        assert_eq!(
            e.to_string(),
            "The conversion took longer than 5 seconds and was stopped."
        );
        let e = ConvertError::BackendUnavailable {
            backend: "python",
            hint: "Run X.".into(),
        };
        assert_eq!(
            e.to_string(),
            "The python converter is not available. Run X."
        );
        let e = ConvertError::ZipTooLarge { limit: 10 };
        assert!(e.to_string().contains("zip bomb"));
    }
}
