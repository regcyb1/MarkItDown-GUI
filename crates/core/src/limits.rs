//! Input limits: maximum size and zip-bomb protection.

use std::io::{self, Cursor, Read};

use crate::{ConvertError, ConvertOptions, Format};

/// All input checks, run by every backend before converting.
///
/// Archive limits apply to anything that opens as a ZIP, not just detected
/// DOCX/PPTX/XLSX: a ZIP with a prefix (or EPUB, plain .zip…) still unpacks
/// inside MarkItDown.
pub(crate) fn validate(
    bytes: &[u8],
    format: Format,
    opts: &ConvertOptions,
) -> Result<(), ConvertError> {
    check_size(bytes.len() as u64, opts)?;
    match zip::ZipArchive::new(Cursor::new(bytes)) {
        Ok(_) => check_zip(bytes, opts),
        Err(e) if format.is_zip() => Err(invalid(e)),
        Err(_) => Ok(()),
    }
}

/// Reject inputs larger than `opts.max_input_bytes`.
pub(crate) fn check_size(size: u64, opts: &ConvertOptions) -> Result<(), ConvertError> {
    if size > opts.max_input_bytes {
        return Err(ConvertError::InputTooLarge {
            size,
            limit: opts.max_input_bytes,
        });
    }
    Ok(())
}

/// Reject ZIP archives with too many entries or too much unpacked data.
///
/// Declared sizes are checked first (cheap), then every entry is actually
/// decompressed with a running cap, because headers can lie.
pub(crate) fn check_zip(bytes: &[u8], opts: &ConvertOptions) -> Result<(), ConvertError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(invalid)?;
    let limit = opts.max_unzipped_bytes;
    if archive.len() > opts.max_zip_entries {
        return Err(ConvertError::TooManyZipEntries {
            count: archive.len(),
            limit: opts.max_zip_entries,
        });
    }
    let declared = (0..archive.len())
        .filter_map(|i| archive.by_index_raw(i).ok().map(|f| f.size()))
        .fold(0u64, u64::saturating_add);
    if declared > limit {
        return Err(ConvertError::ZipTooLarge { limit });
    }
    let mut total = 0u64;
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(invalid)?;
        // Read at most one byte past the remaining budget.
        let budget = limit.saturating_sub(total).saturating_add(1);
        total = total.saturating_add(io::copy(&mut entry.take(budget), &mut io::sink())?);
        if total > limit {
            return Err(ConvertError::ZipTooLarge { limit });
        }
    }
    Ok(())
}

fn invalid(e: zip::result::ZipError) -> ConvertError {
    ConvertError::InvalidDocument(e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn make_zip(entries: usize, bytes_each: usize) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let o = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for i in 0..entries {
            w.start_file(format!("f{i}.xml"), o).unwrap();
            w.write_all(&vec![0u8; bytes_each]).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn size_limit() {
        let o = ConvertOptions {
            max_input_bytes: 10,
            ..Default::default()
        };
        assert!(check_size(10, &o).is_ok());
        assert!(matches!(
            check_size(11, &o),
            Err(ConvertError::InputTooLarge {
                size: 11,
                limit: 10
            })
        ));
    }

    #[test]
    fn zip_bomb_refused() {
        // 8 MiB of zeros compresses to a few KB.
        let bomb = make_zip(1, 8 * 1024 * 1024);
        assert!(bomb.len() < 64 * 1024);
        let o = ConvertOptions {
            max_unzipped_bytes: 1024 * 1024,
            ..Default::default()
        };
        assert!(matches!(
            check_zip(&bomb, &o),
            Err(ConvertError::ZipTooLarge { .. })
        ));
    }

    #[test]
    fn too_many_entries_refused() {
        let z = make_zip(20, 1);
        let o = ConvertOptions {
            max_zip_entries: 10,
            ..Default::default()
        };
        assert!(matches!(
            check_zip(&z, &o),
            Err(ConvertError::TooManyZipEntries {
                count: 20,
                limit: 10
            })
        ));
    }

    #[test]
    fn max_limit_does_not_overflow() {
        let o = ConvertOptions {
            max_unzipped_bytes: u64::MAX,
            ..Default::default()
        };
        assert!(check_zip(&make_zip(2, 1000), &o).is_ok());
    }

    #[test]
    fn prefixed_zip_still_checked() {
        let mut data = b"PREAMBLE".to_vec();
        data.extend(make_zip(1, 8 * 1024 * 1024));
        let o = ConvertOptions {
            max_unzipped_bytes: 1024,
            ..Default::default()
        };
        assert!(matches!(
            validate(&data, Format::Unknown, &o),
            Err(ConvertError::ZipTooLarge { .. })
        ));
        assert!(validate(b"plain text", Format::Txt, &o).is_ok());
    }

    #[test]
    fn small_zip_ok_and_garbage_invalid() {
        assert!(check_zip(&make_zip(3, 100), &ConvertOptions::default()).is_ok());
        assert!(matches!(
            validate(b"PK\x03\x04junk", Format::Docx, &ConvertOptions::default()),
            Err(ConvertError::InvalidDocument(_))
        ));
    }
}
