mod app;
mod autostart;
mod commands;
pub mod directory;
mod i18n;
pub mod model;
mod ring;
pub mod sip;
pub mod store;
mod tray;

use tauri::Manager;

/// Command-line flag used by the autostart entry: start in the tray, no window.
pub(crate) const TRAY_ARG: &str = "--tray";

fn keep_in_tray(app: &tauri::AppHandle) -> bool {
    app.try_state::<app::App>().is_none_or(|a| a.cfg.lock().unwrap().settings.keep_in_tray)
}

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
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        // The main window remembers its position, size and maximized state; the settings window is placed beside it by tray.rs.
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(tauri_plugin_window_state::StateFlags::POSITION | tauri_plugin_window_state::StateFlags::SIZE)
                .with_denylist(&["settings"])
                // New file: the old `.window-state.json` was saved without SIZE (width/height 0), and restoring it
                // shrank the window to nothing.
                .with_filename("window-state-v2.json")
                .build(),
        )
        .setup(move |app| {
            // The config first: it sets the language of the tray menu.
            app::start(app.handle())?;
            tray::create(app.handle())?;
            if !hidden {
                tray::show_window(app.handle());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::get_config,
            commands::save_account,
            commands::delete_account,
            commands::set_default_account,
            commands::set_account_enabled,
            commands::save_settings,
            commands::list_audio_devices,
            commands::test_ring,
            commands::stop_ring_test,
            commands::preview_volumes,
            commands::dial,
            commands::answer,
            commands::hangup,
            commands::hold,
            commands::mute,
            commands::dtmf,
            commands::key_tone,
            commands::blind_transfer,
            commands::complete_attended,
            commands::pickup,
            commands::voicemail,
            commands::get_history,
            commands::clear_history,
            commands::remove_history,
            commands::get_contacts,
            commands::save_contact,
            commands::delete_contacts,
            commands::import_contacts,
            commands::directory_folders,
            commands::save_directory,
            commands::delete_directory,
            commands::update_directory,
            commands::open_window
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| match event {
            // keep_in_tray off ("Minimiser dans la barre des tâches"): closing the main window quits.
            tauri::RunEvent::WindowEvent { label, event: tauri::WindowEvent::Destroyed, .. } if label == "main" && !keep_in_tray(app) => tray::quit(app),
            // The settings window blocks the main one (tray::open_window): focusing the main window focuses the settings.
            tauri::RunEvent::WindowEvent {
                label, event: tauri::WindowEvent::Focused(true), ..
            } if label == "main" => {
                if let Some(settings) = app.get_webview_window("settings") {
                    let _ = settings.set_focus();
                }
            }
            // Closing the window keeps Voxophone in the tray; only "Quitter" (app.exit) carries an exit code.
            tauri::RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
            // Any other way out still hangs up and unregisters (a no-op after "Quitter").
            tauri::RunEvent::Exit => {
                if let Some(state) = app.try_state::<app::App>() {
                    state.shutdown();
                }
            }
            _ => {}
        });
}
