//! The [`Converter`] trait and its backends.

mod archive;
mod code;
mod epub;
mod image;
mod msg;
pub mod native;
mod pdf;
pub mod python;
mod rss;
mod xml;

use crate::{ConvertError, ConvertOptions, ConvertResult, Format};

/// A conversion backend.
pub trait Converter: Send + Sync {
    /// Short name: "native" or "python".
    fn name(&self) -> &'static str;
    /// Whether this backend can convert `format`.
    fn supports(&self, format: Format) -> bool;
    /// Convert `input` (already detected as `format`) to Markdown.
    /// `ext_hint` is the original file extension, used when `format` is [`Format::Unknown`].
    fn convert(
        &self,
        input: &[u8],
        format: Format,
        ext_hint: Option<&str>,
        opts: &ConvertOptions,
    ) -> Result<ConvertResult, ConvertError>;
}
