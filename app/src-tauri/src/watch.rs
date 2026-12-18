//! Watch-folder mode: emit `watch-file` events for new/changed supported files.
//! The UI converts and saves them like dropped files.

use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use docdrop_core::has_folder_extension;
use notify_debouncer_mini::notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{new_debouncer, DebounceEventResult, DebouncedEventBatch, Debouncer};
use tauri::{AppHandle, Emitter, State};

/// The running watcher, if any. Dropping it stops watching.
#[derive(Default)]
pub struct WatchState(Mutex<Option<Debouncer<RecommendedWatcher>>>);

/// Start watching `dir` (replaces any previous watch).
#[tauri::command]
pub fn start_watch(
    app: AppHandle,
    state: State<'_, WatchState>,
    dir: String,
) -> Result<(), String> {
    let mut debouncer = new_debouncer(
        Duration::from_millis(500),
        move |res: DebounceEventResult| {
            if let Ok(DebouncedEventBatch::Events(events)) = res {
                for e in events {
                    if e.path.is_file() && has_folder_extension(&e.path) {
                        let _ = app.emit("watch-file", e.path.display().to_string());
                    }
                }
            }
        },
    )
    .map_err(|e| format!("Could not start watching: {e}"))?;
    debouncer
        .watcher()
        .watch(Path::new(&dir), RecursiveMode::Recursive)
        .map_err(|e| format!("Could not watch {dir}: {e}"))?;
    *state
        .0
        .lock()
        .map_err(|_| "Watcher state is unavailable.")? = Some(debouncer);
    Ok(())
}

/// Stop watching.
#[tauri::command]
pub fn stop_watch(state: State<'_, WatchState>) -> Result<(), String> {
    *state
        .0
        .lock()
        .map_err(|_| "Watcher state is unavailable.")? = None;
    Ok(())
}
