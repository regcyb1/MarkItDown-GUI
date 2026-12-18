//! Writing Markdown output without ever touching the input file.

use std::io::Write;
use std::path::Path;

use crate::ConvertError;

/// Write `markdown` to `dest`, refusing if `dest` is (or links to) `source`.
///
/// The text goes to a temp file in the same folder, which is then renamed over
/// `dest`. Renaming replaces the directory entry itself, so a symlink or hard
/// link at `dest` is replaced instead of writing through to its target.
///
/// ```
/// let dir = tempfile::tempdir().unwrap();
/// let src = dir.path().join("a.csv");
/// std::fs::write(&src, "x,y").unwrap();
/// docdrop_core::write_output(&src, &dir.path().join("a.md"), "| x |").unwrap();
/// assert!(docdrop_core::write_output(&src, &src, "oops").is_err());
/// ```
pub fn write_output(source: &Path, dest: &Path, markdown: &str) -> Result<(), ConvertError> {
    if dest == source || same_file(source, dest) {
        return Err(ConvertError::WouldOverwriteInput);
    }
    let parent = match dest.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    std::fs::create_dir_all(parent)?;
    let mut tmp = tempfile::Builder::new()
        .prefix(".docdrop-")
        .tempfile_in(parent)?;
    tmp.write_all(markdown.as_bytes())?;
    tmp.persist(dest).map_err(|e| ConvertError::Io(e.error))?;
    Ok(())
}

/// True when both paths exist and resolve to the same file (symlinks followed).
fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_replaces() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("a.csv");
        let dest = dir.path().join("out/a.md");
        std::fs::write(&src, "keep").unwrap();
        write_output(&src, &dest, "one").unwrap();
        write_output(&src, &dest, "two").unwrap();
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "two");
        assert_eq!(std::fs::read_to_string(&src).unwrap(), "keep");
    }

    #[test]
    fn refuses_same_path_spelled_differently() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("a.md");
        std::fs::write(&src, "keep").unwrap();
        let alias = dir.path().join(".").join("a.md");
        assert!(matches!(
            write_output(&src, &alias, "x"),
            Err(ConvertError::WouldOverwriteInput)
        ));
        assert_eq!(std::fs::read_to_string(&src).unwrap(), "keep");
    }

    #[cfg(unix)]
    #[test]
    fn symlink_to_input_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("notes.csv");
        let link = dir.path().join("notes.md");
        std::fs::write(&src, "a,b").unwrap();
        std::os::unix::fs::symlink(&src, &link).unwrap();
        assert!(write_output(&src, &link, "md").is_err());
        assert_eq!(std::fs::read_to_string(&src).unwrap(), "a,b");
    }

    #[test]
    fn hard_link_is_replaced_not_written_through() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("notes.csv");
        let link = dir.path().join("notes.md");
        std::fs::write(&src, "a,b").unwrap();
        std::fs::hard_link(&src, &link).unwrap();
        // canonicalize differs for hard links, so the write goes ahead, but via rename.
        write_output(&src, &link, "md").unwrap();
        assert_eq!(std::fs::read_to_string(&src).unwrap(), "a,b");
        assert_eq!(std::fs::read_to_string(&link).unwrap(), "md");
    }
}
