//! `docdrop watch <dir>`: convert files as they appear or change.

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Context, Result};
use docdrop_core::{convert_file, has_folder_extension, ConvertOptions};
use notify_debouncer_mini::notify::RecursiveMode;
use notify_debouncer_mini::{new_debouncer, DebouncedEventBatch};

use crate::{write_markdown, Job};

/// Watch `dir` until the process is stopped. Only supported extensions are
/// converted; `.md` files (our own outputs) are never picked up.
pub fn run(dir: &Path, output: Option<&Path>, opts: ConvertOptions) -> Result<()> {
    let dir = dir
        .canonicalize()
        .with_context(|| format!("{} does not exist", dir.display()))?;
    let (tx, rx) = mpsc::channel();
    let mut debouncer = new_debouncer(Duration::from_millis(500), tx)
        .context("could not start the file watcher")?;
    debouncer
        .watcher()
        .watch(&dir, RecursiveMode::Recursive)
        .with_context(|| format!("could not watch {}", dir.display()))?;
    eprintln!("Watching {} (press Ctrl+C to stop)", dir.display());

    for batch in rx {
        let events = match batch {
            Ok(DebouncedEventBatch::Events(events)) => events,
            Ok(_) => continue,
            Err(e) => {
                eprintln!("watch error: {e}");
                continue;
            }
        };
        for event in events {
            let src = &event.path;
            if !src.is_file() || !has_folder_extension(src) {
                continue;
            }
            let rel = src.strip_prefix(&dir).unwrap_or(src).with_extension("md");
            let job = Job {
                src: src.clone(),
                rel_out: rel,
            };
            let result = convert_file(src, &opts)
                .map_err(anyhow::Error::from)
                .and_then(|r| write_markdown(&job, output, &r.markdown));
            match result {
                Ok(dest) => eprintln!("ok    {} -> {}", src.display(), dest.display()),
                Err(e) => eprintln!("FAIL  {}: {e:#}", src.display()),
            }
        }
    }
    Ok(())
}
