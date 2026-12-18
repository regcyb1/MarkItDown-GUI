//! Native image → Markdown: pixel size plus EXIF metadata (the same fields
//! MarkItDown reads with exiftool, without any external program), then any
//! text in the picture via OCR.

use std::io::Cursor;

use exif::{In, Tag, Value};

use crate::{ocr, ConvertError, ConvertOptions};

/// Metadata lines plus a "Text in image" section; second value = warnings.
pub(crate) fn convert(
    data: &[u8],
    opts: &ConvertOptions,
) -> Result<(String, Vec<String>), ConvertError> {
    let mut md = metadata(data)?;
    let mut warnings = Vec::new();
    match ocr::engine(opts) {
        Ok(None) => {}
        Ok(Some(engine)) => match ocr::decode(data).and_then(|img| ocr::read_text(&engine, &img)) {
            Ok(text) if !text.is_empty() => md.push_str(&format!("\n## Text in image\n\n{text}\n")),
            Ok(_) => {}
            Err(e) => warnings.push(format!("Could not read text in the image: {e}")),
        },
        Err(warning) => warnings.push(warning),
    }
    Ok((md, warnings))
}

/// `Key: value` lines, like MarkItDown's image output.
fn metadata(data: &[u8]) -> Result<String, ConvertError> {
    let size =
        imagesize::blob_size(data).map_err(|e| ConvertError::InvalidDocument(e.to_string()))?;
    let mut md = format!("ImageSize: {}x{}\n", size.width, size.height);
    let Ok(exif) = exif::Reader::new().read_from_container(&mut Cursor::new(data)) else {
        return Ok(md); // no EXIF is normal (e.g. most PNGs)
    };
    for (label, tag) in [
        ("ImageDescription", Tag::ImageDescription),
        ("Artist", Tag::Artist),
        ("DateTimeOriginal", Tag::DateTimeOriginal),
        ("CreateDate", Tag::DateTimeDigitized),
    ] {
        if let Some(text) = exif
            .get_field(tag, In::PRIMARY)
            .and_then(|f| ascii(&f.value))
        {
            md.push_str(&format!("{label}: {text}\n"));
        }
    }
    if let Some(pos) = gps_position(&exif) {
        md.push_str(&format!("GPSPosition: {pos}\n"));
    }
    Ok(md)
}

fn ascii(v: &Value) -> Option<String> {
    let Value::Ascii(parts) = v else { return None };
    let text = String::from_utf8_lossy(parts.first()?).trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// exiftool style: `51 deg 30' 12.50" N, 0 deg 7' 39.00" W`.
fn gps_position(exif: &exif::Exif) -> Option<String> {
    let coord = |value: Tag, reference: Tag| -> Option<String> {
        let Value::Rational(r) = &exif.get_field(value, In::PRIMARY)?.value else {
            return None;
        };
        let [d, m, s] = [r.first()?, r.get(1)?, r.get(2)?].map(|x| x.to_f64());
        let dir = ascii(&exif.get_field(reference, In::PRIMARY)?.value)?;
        Some(format!("{d} deg {m}' {s:.2}\" {dir}"))
    };
    Some(format!(
        "{}, {}",
        coord(Tag::GPSLatitude, Tag::GPSLatitudeRef)?,
        coord(Tag::GPSLongitude, Tag::GPSLongitudeRef)?
    ))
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

    #[test]
    fn jpeg_with_exif() {
        let md = metadata(&fixture("jpg/sample.jpg")).unwrap();
        assert_eq!(
            md,
            "ImageSize: 64x48\nImageDescription: A blue test square\nArtist: DocDrop Fixtures\n\
             DateTimeOriginal: 2024:05:06 07:08:09\nCreateDate: 2024:05:06 07:08:09\n\
             GPSPosition: 51 deg 30' 12.50\" N, 0 deg 7' 39.00\" W\n"
        );
    }

    #[test]
    fn png_without_exif() {
        assert_eq!(
            metadata(&fixture("png/sample.png")).unwrap(),
            "ImageSize: 32x16\n"
        );
    }

    #[test]
    fn truncated_image_is_invalid() {
        assert!(matches!(
            metadata(b"\x89PNG\r\n\x1a\n"),
            Err(ConvertError::InvalidDocument(_))
        ));
    }
}
