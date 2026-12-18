//! Menu-bar (macOS) / system-tray (Windows, Linux) icon so DocDrop is one
//! click away. Closing the window hides it; Quit in the tray menu exits.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

/// Build the tray icon and its menu.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open DocDrop", true, None::<&str>)?;
    let files = MenuItem::with_id(app, "files", "Convert Files…", true, None::<&str>)?;
    let folder = MenuItem::with_id(app, "folder", "Convert Folder…", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit DocDrop", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &files, &folder, &sep, &quit])?;

    TrayIconBuilder::with_id("docdrop")
        // Template icon: macOS tints it to match the menu bar (plain icon elsewhere).
        .icon_templated(tauri::image::Image::from_bytes(include_bytes!(
            "../icons/tray.png"
        ))?)
        .tooltip("DocDrop")
        .menu(&menu)
        // macOS menu-bar items open their menu on click; elsewhere left click opens the window.
        .show_menu_on_left_click(cfg!(target_os = "macos"))
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show(app),
            // The window owns the pickers and queue; ask it to open one.
            "files" | "folder" => {
                show(app);
                let _ = app.emit("tray-pick", event.id.as_ref());
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            // Windows/Linux: left click opens the window (macOS shows the menu).
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                if !cfg!(target_os = "macos") {
                    show(tray.app_handle());
                }
            }
        })
        .build(app)?;
    Ok(())
}

/// Bring the main window back (it may be hidden, not closed).
pub fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}
