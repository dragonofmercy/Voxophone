use crate::i18n::t;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Theme, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const TRAY_ID: &str = "main";
static QUITTING: AtomicBool = AtomicBool::new(false);

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "open", t("tray.open"), true, None::<&str>)?,
            &MenuItem::with_id(app, "settings", t("tray.settings"), true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", t("tray.quit"), true, None::<&str>)?,
        ],
    )?;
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

/// Logical position of a window of logical `size` next to the main window, inside its monitor's work area.
// shortcut: uses the inner size, so the frame can overhang the work area by a few pixels; fine for a dialog-like window.
fn beside_main(app: &AppHandle, size: (f64, f64)) -> Option<(f64, f64)> {
    let main = app.get_webview_window("main")?;
    let (pos, outer, monitor) = (main.outer_position().ok()?, main.outer_size().ok()?, main.current_monitor().ok()??);
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let parent = (pos.x as f64, pos.y as f64, outer.width as f64, outer.height as f64);
    let bounds = (area.position.x as f64, area.position.y as f64, area.size.width as f64, area.size.height as f64);
    let (x, y) = beside(parent, (size.0 * scale, size.1 * scale), bounds, 16.0 * scale);
    Some((x / scale, y / scale))
}

/// Top-left corner (physical) of a `size` box `gap` left of `parent` (x, y, w, h), tops aligned; on its right when the
/// left side does not fit in `area` (x, y, w, h); clamped into `area` when neither fits.
fn beside(parent: (f64, f64, f64, f64), size: (f64, f64), area: (f64, f64, f64, f64), gap: f64) -> (f64, f64) {
    let clamp = |v: f64, lo: f64, len: f64, max: f64| v.min(lo + max - len).max(lo);
    let left = parent.0 - gap - size.0;
    let right = parent.0 + parent.2 + gap;
    let x = if left >= area.0 {
        left
    } else if right + size.0 <= area.0 + area.2 {
        right
    } else {
        clamp(left, area.0, size.0, area.2)
    };
    (x, clamp(parent.1, area.1, size.1, area.3))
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
    let window = match app.get_webview_window("settings") {
        Some(window) => {
            let _ = window.emit_to("settings", "section", section);
            window
        }
        None => {
            let builder = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App(format!("index.html#{section}").into()));
            // Same height as the main window (never under the minimum), beside it.
            let height = main_height(app).map_or(SETTINGS_SIZE.1, |h| h.max(SETTINGS_SIZE.1));
            let builder = match beside_main(app, (SETTINGS_SIZE.0, height)) {
                Some((x, y)) => builder.position(x, y),
                None => builder.center(),
            };
            // Owned by the main window (stays above it, minimizes with it), which it blocks while open.
            let builder = match app.get_webview_window("main") {
                Some(main) => match builder.parent(&main) {
                    Ok(builder) => builder,
                    Err(e) => {
                        eprintln!("tray: settings window parent failed: {e}");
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
                                let _ = main.set_enabled(true);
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
                    None => return,
                },
            }
        }
    };
    // Blocked while the settings are open, incoming calls included: they are answered once the settings are closed.
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.set_enabled(false);
        // The main window dims itself while blocked.
        let _ = main.emit_to("main", "blocked", true);
    }
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

#[cfg(test)]
mod tests {
    use super::beside;

    const AREA: (f64, f64, f64, f64) = (0.0, 0.0, 1920.0, 1040.0);

    #[test]
    fn settings_window_goes_left_of_main_when_it_fits() {
        assert_eq!(beside((1500.0, 200.0, 320.0, 640.0), (760.0, 520.0), AREA, 16.0), (724.0, 200.0));
    }

    #[test]
    fn settings_window_falls_back_to_the_right_of_main() {
        assert_eq!(beside((100.0, 200.0, 320.0, 640.0), (760.0, 520.0), AREA, 16.0), (436.0, 200.0));
    }

    #[test]
    fn settings_window_is_clamped_when_neither_side_fits() {
        // Also on a second monitor, with the main window low on the screen.
        let area = (1920.0, 0.0, 1280.0, 1000.0);
        assert_eq!(beside((2300.0, 900.0, 320.0, 640.0), (760.0, 520.0), area, 16.0), (1920.0, 480.0));
    }
}
