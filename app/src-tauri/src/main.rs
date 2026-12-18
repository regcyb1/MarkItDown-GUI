// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod tray;
mod watch;

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(watch::WatchState::default())
        .setup(|app| Ok(tray::create(app.handle())?))
        // Closing the window keeps DocDrop in the menu bar / tray (and any watch running).
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::convert,
            commands::expand_paths,
            commands::python_available,
            commands::render_markdown,
            commands::save_markdown,
            watch::start_watch,
            watch::stop_watch,
        ])
        .build(tauri::generate_context!());
    let app = match app {
        Ok(app) => app,
        Err(e) => {
            eprintln!("DocDrop could not start: {e}");
            std::process::exit(1);
        }
    };
    app.run(|_app, _event| {
        // macOS: clicking the Dock icon brings the hidden window back.
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = _event {
            tray::show(_app);
        }
    });
}
