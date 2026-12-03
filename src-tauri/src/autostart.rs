use auto_launch::{AutoLaunch, AutoLaunchBuilder, WindowsEnableMode};

/// Per-user Run entry (HKCU, never HKLM) with a quoted exe path, so a path containing spaces still launches.
fn autolaunch() -> Result<AutoLaunch, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    AutoLaunchBuilder::new()
        .set_app_name("Voxophone")
        .set_app_path(&format!("\"{}\"", exe.display()))
        .set_args(&[crate::TRAY_ARG])
        .set_windows_enable_mode(WindowsEnableMode::CurrentUser)
        .build()
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn get_autostart() -> Result<bool, String> {
    autolaunch()?.is_enabled().map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    // Dev and release share the "Voxophone" Run entry: enabling from dev would register the debug exe, disabling would remove the release's entry.
    if cfg!(debug_assertions) {
        return Err("Le démarrage avec Windows ne peut pas etre modifie depuis une version de développement".into());
    }
    let launch = autolaunch()?;
    if enabled { launch.enable() } else { launch.disable() }.map_err(|e| e.to_string())?;
    if !enabled && launch.is_enabled().map_err(|e| e.to_string())? {
        return Err("Voxophone est encore lancé pour tous les utilisateurs (registre HKLM) : supprimez cette entrée en administrateur".into());
    }
    Ok(())
}
