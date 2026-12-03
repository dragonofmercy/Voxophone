mod autostart;
pub mod model;
pub mod sip;
pub mod store;
mod tray;

/// Command-line flag used by the autostart entry: start in the tray, no window.
pub(crate) const TRAY_ARG: &str = "--tray";

pub fn run() {
    let hidden = std::env::args().any(|a| a == TRAY_ARG);
    tauri::Builder::default()
        // Must be the first plugin: a second launch only shows this instance's window.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Runs inside the WM_COPYDATA window proc: building the WebView2 window there can fail, so go through a thread.
            let app = app.clone();
            std::thread::spawn(move || tray::show_window(&app));
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        // Fixed-size window: only the position is remembered.
        .plugin(tauri_plugin_window_state::Builder::new().with_state_flags(tauri_plugin_window_state::StateFlags::POSITION).build())
        .setup(move |app| {
            tray::create(app.handle())?;
            if !hidden {
                tray::show_window(app.handle());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![autostart::get_autostart, autostart::set_autostart])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app, event| {
            // Closing the window keeps Voxophone in the tray; only "Quitter" (app.exit) carries an exit code.
            if let tauri::RunEvent::ExitRequested { code: None, api, .. } = event {
                api.prevent_exit();
            }
        });
}
