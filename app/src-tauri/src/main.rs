// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod watch;

fn main() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(watch::WatchState::default())
        .invoke_handler(tauri::generate_handler![
            commands::convert,
            commands::expand_paths,
            commands::python_available,
            commands::render_markdown,
            commands::save_markdown,
            watch::start_watch,
            watch::stop_watch,
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("DocDrop could not start: {e}");
        std::process::exit(1);
    }
}
