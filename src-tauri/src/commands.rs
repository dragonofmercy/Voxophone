//! Tauri commands: thin wrappers over `App`; every change is followed by a `state` event.
use crate::app::{resolve_key, App};
use crate::directory::{self, ews};
use crate::i18n::t;
use crate::model::contacts::Contact;
use crate::model::state::{AppState, HistoryEntry};
use crate::sip::{pickup_uri, AudioDevice, CallId, SipCommand};
use crate::store::{self, Account, Config, Directory, Settings};
use serde::Serialize;
use std::collections::HashSet;
use std::time::Duration;
use tauri::{AppHandle, State};

type Res<T = ()> = Result<T, String>;

#[tauri::command]
pub fn get_state(app: State<'_, App>) -> AppState {
    app.state.lock().unwrap().clone()
}

/// Passwords are never part of it (Credential Manager only).
#[tauri::command]
pub fn get_config(app: State<'_, App>) -> Config {
    app.cfg.lock().unwrap().clone()
}

#[tauri::command]
pub fn save_account(app: State<'_, App>, handle: AppHandle, account: Account, password: Option<String>) -> Res {
    // Also on error: a password-store failure still saved the account, which must appear (with "Mot de passe manquant").
    let saved = app.save_account(account, password);
    app.emit_state(&handle);
    saved
}

#[tauri::command]
pub fn delete_account(app: State<'_, App>, handle: AppHandle, key: String) -> Res {
    // Also on error: the account is gone even when its contacts could not be deleted.
    let deleted = app.delete_account(&key);
    directory::emit_contacts(&handle);
    app.emit_state(&handle);
    deleted
}

#[tauri::command]
pub fn set_default_account(app: State<'_, App>, handle: AppHandle, key: String) -> Res {
    app.set_default_account(&key)?;
    app.emit_state(&handle);
    Ok(())
}

#[tauri::command]
pub fn set_account_enabled(app: State<'_, App>, handle: AppHandle, key: String, on: bool) -> Res {
    app.set_account_enabled(&key, on)?;
    app.emit_state(&handle);
    Ok(())
}

#[tauri::command]
pub fn save_settings(handle: AppHandle, app: State<'_, App>, settings: Settings) -> Res {
    let old = app.cfg.lock().unwrap().settings.clone();
    let result = app.save_settings(settings);
    let new = app.cfg.lock().unwrap().settings.clone();
    if new.language != old.language {
        crate::tray::retranslate(&handle);
    }
    // On the state event both windows switch language, and the main one reads the settings and the history names again.
    let contacts = |s: &Settings| (s.phonebook_per_account, s.names_start_with, s.sort_names_by);
    if new.language != old.language || contacts(&new) != contacts(&old) {
        app.emit_state(&handle);
    }
    result
}

/// Waits on the SIP thread, so off the main thread.
#[tauri::command(async)]
pub fn list_audio_devices(app: State<'_, App>) -> Res<Vec<AudioDevice>> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.send(SipCommand::ListAudioDevices(tx));
    rx.recv_timeout(Duration::from_secs(3)).map_err(|_| t("errors.sipEngineUnavailable"))
}

/// Plays the saved ringtone for a few seconds on the ring output.
#[tauri::command]
pub fn test_ring(app: State<'_, App>) {
    app.ringer.test(&app.cfg.lock().unwrap().settings);
}

/// Applies volumes (percent) live while a slider is dragged, without saving: `save_settings` on release persists them.
#[tauri::command]
pub fn preview_volumes(app: State<'_, App>, mic: u16, speaker: u16, ring: u16) {
    app.preview_volumes(mic, speaker, ring);
}

#[tauri::command]
pub fn stop_ring_test(app: State<'_, App>) {
    app.ringer.stop_test();
}

#[tauri::command]
pub fn dial(app: State<'_, App>, key: Option<String>, input: String) -> Res {
    let key = resolve_key(&app.cfg.lock().unwrap(), key).ok_or_else(|| t("common.noAccount"))?;
    app.send(SipCommand::MakeCall { key, uri: input });
    Ok(())
}

#[tauri::command]
pub fn answer(app: State<'_, App>, call: CallId) {
    app.send(SipCommand::Answer(call));
}

#[tauri::command]
pub fn hangup(app: State<'_, App>, call: CallId) {
    app.send(SipCommand::Hangup(call));
}

/// The held flag only changes when the engine reports the real media state (`SipEvent::Held`).
#[tauri::command]
pub fn hold(app: State<'_, App>, call: CallId, on: bool) {
    app.send(SipCommand::Hold(call, on));
}

/// Like hold: the muted flag only changes when the engine reports it applied the change (`SipEvent::Muted`).
#[tauri::command]
pub fn mute(app: State<'_, App>, call: CallId, on: bool) {
    app.send(SipCommand::Mute(call, on));
}

#[tauri::command]
pub fn dtmf(app: State<'_, App>, call: CallId, digits: String) {
    app.send(SipCommand::Dtmf(call, digits));
}

#[tauri::command]
pub fn key_tone(app: State<'_, App>, digit: char) {
    app.send(SipCommand::KeyTone(digit));
}

#[tauri::command]
pub fn blind_transfer(app: State<'_, App>, handle: AppHandle, call: CallId, target: String) {
    app.state.lock().unwrap().clear_error(call);
    app.emit_state(&handle);
    app.send(SipCommand::BlindTransfer(call, target));
}

#[tauri::command]
pub fn complete_attended(app: State<'_, App>, handle: AppHandle, held: CallId, consult: CallId) {
    app.state.lock().unwrap().clear_error(held);
    app.emit_state(&handle);
    app.send(SipCommand::CompleteAttended { held, consult });
}

/// Directed pickup of the call ringing on `extension`, through the account's pickup prefix.
#[tauri::command]
pub fn pickup(app: State<'_, App>, key: String, extension: String) -> Res {
    let uri = {
        let cfg = app.cfg.lock().unwrap();
        let a = cfg.accounts.iter().find(|a| a.key == key).ok_or_else(|| t("errors.unknownAccount"))?;
        let prefix = if a.pickup_prefix.is_empty() { "**" } else { &a.pickup_prefix };
        pickup_uri(prefix, &extension, &a.server)
    };
    app.send(SipCommand::MakeCall { key, uri });
    Ok(())
}

/// Calls the voicemail number of the default account.
#[tauri::command]
pub fn voicemail(app: State<'_, App>) -> Res {
    let (key, number) = {
        let cfg = app.cfg.lock().unwrap();
        let a = cfg.accounts.iter().find(|a| a.is_default).ok_or_else(|| t("common.noAccount"))?;
        (a.key.clone(), crate::app::voicemail_number(a).to_string())
    };
    app.send(SipCommand::MakeCall { key, uri: number });
    Ok(())
}

/// Oldest first.
#[tauri::command]
pub fn get_history(app: State<'_, App>) -> Vec<HistoryEntry> {
    app.history()
}

#[tauri::command]
pub fn clear_history(app: State<'_, App>, handle: AppHandle, key: String) -> Res {
    store::clear_history(&app.dir, &key).map_err(|e| {
        eprintln!("store: clear history failed: {e}");
        t("errors.clearHistory")
    })?;
    // The windows re-read the history on each state event.
    app.emit_state(&handle);
    Ok(())
}

#[tauri::command]
pub fn remove_history(app: State<'_, App>, handle: AppHandle, at_ms: u64, remote: String) -> Res {
    store::remove_history(&app.dir, at_ms, &remote).map_err(|e| {
        eprintln!("store: remove history entry failed: {e}");
        t("errors.removeHistory")
    })?;
    app.emit_state(&handle);
    Ok(())
}

/// Local contacts of all accounts, then those of the directories.
#[tauri::command]
pub fn get_contacts(app: State<'_, App>) -> Vec<Contact> {
    app.all_contacts()
}

/// A blank id adds the contact. Like the two below, returns the new list; the state event makes the windows re-read the history names.
#[tauri::command]
pub fn save_contact(app: State<'_, App>, handle: AppHandle, contact: Contact) -> Res<Vec<Contact>> {
    let contacts = app.save_contact(contact)?;
    app.emit_state(&handle);
    Ok(contacts)
}

#[tauri::command]
pub fn delete_contacts(app: State<'_, App>, handle: AppHandle, ids: HashSet<String>) -> Res<Vec<Contact>> {
    let contacts = app.delete_contacts(&ids)?;
    app.emit_state(&handle);
    Ok(contacts)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub contacts: Vec<Contact>,
    pub added: usize,
    pub updated: usize,
    /// Rows without a name or a number.
    pub skipped: usize,
}

/// Reads and merges a whole file, so off the main thread.
#[tauri::command(async)]
pub fn import_contacts(app: State<'_, App>, handle: AppHandle, key: String, path: String) -> Res<ImportResult> {
    let result = app.import_contacts(&key, &path)?;
    app.emit_state(&handle);
    Ok(result)
}

/// Signs in to the server of the form and lists its public contact folders, so off the main thread.
#[tauri::command(async)]
pub fn directory_folders(app: State<'_, App>, directory: Directory, password: Option<String>) -> Res<Vec<ews::FolderInfo>> {
    let server = app.directory_server(directory, password)?;
    ews::contact_folders(&server).map_err(|e| e.text())
}

#[tauri::command]
pub fn save_directory(app: State<'_, App>, handle: AppHandle, directory: Directory, password: Option<String>) -> Res {
    // Also on error: the directory may be saved without its password.
    let saved = app.save_directory(directory, password);
    app.emit_state(&handle);
    saved
}

#[tauri::command]
pub fn delete_directory(app: State<'_, App>, handle: AppHandle, id: String) -> Res {
    app.delete_directory(&id)?;
    directory::emit_contacts(&handle);
    app.emit_state(&handle);
    Ok(())
}

/// The state tells how it goes, from the request on.
#[tauri::command]
pub fn update_directory(app: State<'_, App>, handle: AppHandle, id: String) {
    app.update_directory(&id);
    app.emit_state(&handle);
}

/// Async: a sync command runs on the main thread, where building a window deadlocks on Windows.
#[tauri::command]
pub async fn open_window(handle: AppHandle, section: String) {
    crate::tray::open_window(&handle, &section);
}
