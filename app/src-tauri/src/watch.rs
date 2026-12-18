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

/// Start watching `dir`. Any previous watch is stopped first, so a failed
/// switch leaves no watcher running (the UI then shows watching as off).
#[tauri::command]
pub fn start_watch(
    app: AppHandle,
    state: State<'_, WatchState>,
    dir: String,
) -> Result<(), String> {
    replace(&state, &dir, move |path| {
        let _ = app.emit("watch-file", path);
    })
}

fn replace(
    state: &WatchState,
    dir: &str,
    on_file: impl Fn(String) + Send + 'static,
) -> Result<(), String> {
    let mut slot = state
        .0
        .lock()
        .map_err(|_| "Watcher state is unavailable.")?;
    *slot = None;
    *slot = Some(watcher(dir, on_file)?);
    Ok(())
}

fn watcher(
    dir: &str,
    on_file: impl Fn(String) + Send + 'static,
) -> Result<Debouncer<RecommendedWatcher>, String> {
    let mut debouncer = new_debouncer(
        Duration::from_millis(500),
        move |res: DebounceEventResult| {
            if let Ok(DebouncedEventBatch::Events(events)) = res {
                for e in events {
                    if e.path.is_file() && has_folder_extension(&e.path) {
                        on_file(e.path.display().to_string());
                    }
                }
            }
        },
    )
    .map_err(|e| format!("Could not start watching: {e}"))?;
    debouncer
        .watcher()
        .watch(Path::new(dir), RecursiveMode::Recursive)
        .map_err(|e| format!("Could not watch {dir}: {e}"))?;
    Ok(debouncer)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_switch_stops_previous_watcher() {
        let state = WatchState::default();
        let dir = tempfile::tempdir().unwrap();
        replace(&state, dir.path().to_str().unwrap(), |_| {}).unwrap();
        assert!(state.0.lock().unwrap().is_some());
        let missing = dir.path().join("gone");
        assert!(replace(&state, missing.to_str().unwrap(), |_| {}).is_err());
        assert!(
            state.0.lock().unwrap().is_none(),
            "old watcher must be stopped"
        );
    }
}
