use crate::i18n::t;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Theme, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const TRAY_ID: &str = "main";
static QUITTING: AtomicBool = AtomicBool::new(false);

fn menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "open", t("tray.open"), true, None::<&str>)?,
            &MenuItem::with_id(app, "settings", t("tray.settings"), true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", t("tray.quit"), true, None::<&str>)?,
        ],
    )
}

/// After a language change: the texts Rust put on screen outside the webviews.
pub fn retranslate(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY_ID), menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.set_title(&t("tray.settingsWindow"));
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = menu(app)?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(app.default_window_icon().cloned().expect("bundle has an icon"))
        .tooltip("Voxophone")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_window(app),
            "settings" => open_window(app, "general"),
            "quit" => quit(app),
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

const SETTINGS_SIZE: (f64, f64) = (900.0, 520.0);

/// Logical inner height of the main window.
fn main_height(app: &AppHandle) -> Option<f64> {
    let main = app.get_webview_window("main")?;
    Some(main.inner_size().ok()?.height as f64 / main.scale_factor().ok()?)
}

/// Logical position of a window of logical `size` centered on the work area of the main window's monitor.
fn centered_on_main_monitor(app: &AppHandle, size: (f64, f64)) -> Option<(f64, f64)> {
    let monitor = app.get_webview_window("main")?.current_monitor().ok()??;
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let (x, y) = centered((area.position.x as f64, area.position.y as f64, area.size.width as f64, area.size.height as f64), (size.0 * scale, size.1 * scale));
    Some((x / scale, y / scale))
}

/// Top-left corner (physical) of a `size` box centered in `area` (x, y, w, h); a box taller or wider than the area starts at its edge.
fn centered(area: (f64, f64, f64, f64), size: (f64, f64)) -> (f64, f64) {
    (area.0 + ((area.2 - size.0) / 2.0).max(0.0), area.1 + ((area.3 - size.1) / 2.0).max(0.0))
}

/// Hangs up, unregisters and exits. A second call while shutting down does nothing.
pub fn quit(app: &AppHandle) {
    if QUITTING.swap(true, Ordering::SeqCst) {
        return;
    }
    // Shutdown waits up to ~1 s for calls to end: off the main thread, then exit.
    let app = app.clone();
    std::thread::spawn(move || {
        if let Some(state) = app.try_state::<crate::app::App>() {
            state.shutdown();
        }
        app.exit(0);
    });
}

/// Opens the settings window on `section` ("general" or "accounts"), or brings it to front and switches it there.
/// A new window reads the section from the URL hash; an existing one gets a `section` event.
pub fn open_window(app: &AppHandle, section: &str) {
    if !matches!(section, "general" | "accounts") {
        return;
    }
    // Blocked while the settings are open, incoming calls included: they are answered once the settings are closed.
    // Not set_enabled(false): disabling the window makes WebView2 flash what is behind it. Its overlay takes the clicks and
    // lib.rs hands its focus to the settings window instead. Sent first, so the overlay does not wait for the new webview.
    let block = |on: bool| {
        if let Some(main) = app.get_webview_window("main") {
            let _ = main.emit_to("main", "blocked", on);
        }
    };
    block(true);
    let window = match app.get_webview_window("settings") {
        Some(window) => {
            let _ = window.emit_to("settings", "section", section);
            window
        }
        None => {
            let builder = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App(format!("index.html#{section}").into()));
            // Same height as the main window (never under the minimum), centered on its screen.
            let height = main_height(app).map_or(SETTINGS_SIZE.1, |h| h.max(SETTINGS_SIZE.1));
            let builder = match centered_on_main_monitor(app, (SETTINGS_SIZE.0, height)) {
                Some((x, y)) => builder.position(x, y),
                None => builder.center(),
            };
            // Owned by the main window (stays above it, minimizes with it), which it blocks while open.
            let builder = match app.get_webview_window("main") {
                Some(main) => match builder.parent(&main) {
                    Ok(builder) => builder,
                    Err(e) => {
                        eprintln!("tray: settings window parent failed: {e}");
                        block(false);
                        return;
                    }
                },
                None => builder,
            };
            let built = builder
                .title(t("tray.settingsWindow"))
                .inner_size(SETTINGS_SIZE.0, height)
                .min_inner_size(SETTINGS_SIZE.0, SETTINGS_SIZE.1)
                // The BLF grid uses HTML drag and drop, which Tauri's file drop handler would swallow on Windows.
                .disable_drag_drop_handler()
                .theme(Some(Theme::Dark))
                .background_color(tauri::window::Color(0x0a, 0x16, 0x28, 0xff))
                .build();
            match built {
                Ok(window) => {
                    let app = app.clone();
                    window.on_window_event(move |e| {
                        if let WindowEvent::Destroyed = e {
                            if let Some(main) = app.get_webview_window("main") {
                                let _ = main.emit_to("main", "blocked", false);
                                let _ = main.set_focus();
                            }
                        }
                    });
                    window
                }
                // A concurrent call may have built it first (duplicate label): show that one.
                Err(_) => match app.get_webview_window("settings") {
                    Some(window) => window,
                    None => {
                        block(false);
                        return;
                    }
                },
            }
        }
    };
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

#[cfg(test)]
mod tests {
    use super::centered;

    #[test]
    fn settings_window_is_centered_on_the_screen() {
        // On a second monitor too.
        assert_eq!(centered((1920.0, 0.0, 1280.0, 1000.0), (900.0, 600.0)), (2110.0, 200.0));
    }

    #[test]
    fn settings_window_taller_than_the_screen_starts_at_its_top() {
        assert_eq!(centered((0.0, 0.0, 1920.0, 500.0), (900.0, 600.0)), (510.0, 0.0));
    }
}
