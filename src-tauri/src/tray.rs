use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewWindowBuilder};

const TRAY_ID: &str = "main";
static QUITTING: AtomicBool = AtomicBool::new(false);
/// Set by the "Options" item, read once by the window (`take_open_options`): a window created by the click is not listening yet when the event fires.
pub static OPEN_OPTIONS: AtomicBool = AtomicBool::new(false);

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "open", "Ouvrir", true, None::<&str>)?,
            &MenuItem::with_id(app, "options", "Options", true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?,
        ],
    )?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(app.default_window_icon().cloned().expect("bundle has an icon"))
        .tooltip("Voxophone")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_window(app),
            "options" => {
                OPEN_OPTIONS.store(true, Ordering::SeqCst);
                show_window(app);
                let _ = app.emit("open-options", ());
            }
            // A second click while shutting down does nothing.
            "quit" if !QUITTING.swap(true, Ordering::SeqCst) => {
                // Shutdown waits up to ~1 s for calls to end: off the main thread, then exit.
                let app = app.clone();
                std::thread::spawn(move || {
                    if let Some(state) = app.try_state::<crate::app::App>() {
                        state.shutdown();
                    }
                    app.exit(0);
                });
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Brings the window to front, or recreates it (it is destroyed on close to free WebView2).
pub fn show_window(app: &AppHandle) {
    let window = match app.get_webview_window("main") {
        Some(window) => window,
        None => {
            // Built hidden ("visible": false): the window-state plugin moves it before it first appears.
            let config = app.config().app.windows[0].clone();
            match WebviewWindowBuilder::from_config(app, &config).and_then(|b| b.build()) {
                Ok(window) => window,
                // A concurrent call may have built it first (duplicate label): show that one.
                Err(_) => match app.get_webview_window("main") {
                    Some(window) => window,
                    None => return,
                },
            }
        }
    };
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}
