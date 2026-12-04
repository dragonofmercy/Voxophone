use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Theme, WebviewUrl, WebviewWindowBuilder};

const TRAY_ID: &str = "main";
static QUITTING: AtomicBool = AtomicBool::new(false);

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "open", "Ouvrir", true, None::<&str>)?,
            &MenuItem::with_id(app, "accounts", "Comptes", true, None::<&str>)?,
            &MenuItem::with_id(app, "settings", "Paramètres", true, None::<&str>)?,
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
            label @ ("accounts" | "settings") => open_window(app, label),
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

/// Opens the "accounts" or "settings" window, or brings it to front. The frontend picks its view from the window label.
pub fn open_window(app: &AppHandle, label: &str) {
    let (title, width, height) = match label {
        "accounts" => ("Comptes - Voxophone", 360.0, 560.0),
        "settings" => ("Paramètres - Voxophone", 360.0, 440.0),
        _ => return,
    };
    let window = match app.get_webview_window(label) {
        Some(window) => window,
        None => {
            let built = WebviewWindowBuilder::new(app, label, WebviewUrl::default())
                .title(title)
                .inner_size(width, height)
                .resizable(false)
                .maximizable(false)
                .theme(Some(Theme::Dark))
                .background_color(tauri::window::Color(0x0a, 0x16, 0x28, 0xff))
                .build();
            match built {
                Ok(window) => window,
                // A concurrent call may have built it first (duplicate label): show that one.
                Err(_) => match app.get_webview_window(label) {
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
