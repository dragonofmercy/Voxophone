//! Glue between the SIP engine, the UI state and the store, kept by Tauri as managed state.
use crate::commands::ImportResult;
use crate::directory::{self, Updates};
use crate::i18n::{t, t_args};
use crate::model::contacts::{self, Contact, Scope};
use crate::model::state::{AppState, Effect, HistoryEntry, RegView};
use crate::ring::Ringer;
use crate::sip::{AccountCfg, SipCommand, SipEngine, SipEvent};
use crate::store::{self, Account, Config, DirectoryCopy, Hotkey, HotkeyKind, KeyringSecrets, Secrets, Settings};
use crate::tray;
use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, UdpSocket};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

const WATCHDOG_PERIOD: Duration = Duration::from_secs(60);

/// The contacts of all accounts.
#[derive(Default)]
pub struct Phonebook {
    pub list: Vec<Contact>,
    /// `contacts.json` exists but could not be read: never overwrite it.
    blocked: bool,
}

/// `state`, `cfg`, `contacts` and `copies` are never locked together; `updates` is only taken before them, never while one is held.
pub struct App {
    /// None once shut down, or when PJSIP could not start.
    engine: Mutex<Option<SipEngine>>,
    pub state: Mutex<AppState>,
    /// Always the config `store::load` returned, mutated in place: a clone keeps its `save_blocked` flag.
    pub cfg: Mutex<Config>,
    pub contacts: Mutex<Phonebook>,
    /// The contacts of the directories: never in `contacts`, which is what the user edits and `contacts.json` keeps.
    pub copies: Mutex<Vec<DirectoryCopy>>,
    pub updates: Mutex<Updates>,
    /// Tells the `directories` thread that an update is wanted.
    pub wake: Sender<()>,
    pub dir: PathBuf,
    pub secrets: Box<dyn Secrets>,
    pub ringer: Ringer,
}

/// Loads the config, starts the engine and the event and watchdog threads, registers every account.
pub fn start(handle: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let dir = handle.path().app_data_dir()?;
    let cfg = store::load(&dir);
    let (list, blocked) = store::load_contacts(&dir);
    let copies = store::load_directories(&dir, &cfg);
    let locale = crate::i18n::set_language(&cfg.settings.language);
    let (tx, rx) = channel();
    let engine = SipEngine::start(cfg.settings.sip_port, tx).map_err(|e| eprintln!("sip: {e}")).ok();
    let (wake, woken) = channel();
    let h = handle.clone();
    let ringer = Ringer::start(move |error| h.state::<App>().set_ring_error(&h, error));
    handle.manage(App {
        engine: Mutex::new(engine),
        state: Mutex::new(AppState { locale: locale.into(), ..AppState::default() }),
        cfg: Mutex::new(cfg),
        contacts: Mutex::new(Phonebook { list, blocked }),
        copies: Mutex::new(copies),
        updates: Mutex::default(),
        wake,
        dir,
        secrets: Box::new(KeyringSecrets),
        ringer,
    });
    let h = handle.clone();
    std::thread::Builder::new().name("events".into()).spawn(move || run_events(h, rx))?;
    handle.state::<App>().start_accounts();
    let h = handle.clone();
    std::thread::Builder::new().name("watchdog".into()).spawn(move || run_watchdog(h))?;
    handle.state::<App>().sync_directories();
    let h = handle.clone();
    // Never joined: a fetch still waiting on the network ends with the process.
    std::thread::Builder::new().name("directories".into()).spawn(move || directory::run(h, woken))?;
    Ok(())
}

impl App {
    pub fn send(&self, cmd: SipCommand) {
        if let Some(engine) = self.engine.lock().unwrap().as_ref() {
            engine.send(cmd);
        }
    }

    /// Hangs up, unregisters and stops PJSIP (bounded, see `SipEngine::shutdown`); later calls do nothing.
    pub fn shutdown(&self) {
        self.ringer.stop();
        // The engine reports nothing once it shuts down: calls cut here go to the history now.
        let cut = self.state.lock().unwrap().take_calls(now_ms());
        for entry in cut {
            self.record(entry);
        }
        let engine = self.engine.lock().unwrap().take();
        if let Some(engine) = engine {
            engine.shutdown();
        }
    }

    /// Appends an ended call to the history, unless a hotkey keeps it out.
    fn record(&self, mut entry: HistoryEntry) {
        let accounts = self.cfg.lock().unwrap().accounts.clone();
        if hidden_from_history(&accounts, &entry) {
            return;
        }
        if is_voicemail(&accounts, &entry) {
            entry.name = t("recents.voicemail");
        }
        if let Err(e) = store::append_history(&self.dir, &entry) {
            eprintln!("store: history append failed: {e}");
        }
    }

    /// Under the state lock: commands and the event thread both emit, and a snapshot must never overtake a newer one.
    /// (emit only queues the script for the webview, it never waits on the main thread.)
    pub fn emit_state(&self, handle: &AppHandle) {
        let state = self.state.lock().unwrap();
        if let Err(e) = handle.emit("state", &*state) {
            eprintln!("app: emit state failed: {e}");
        }
    }

    /// Emits only on a change: every ring reports.
    fn set_ring_error(&self, handle: &AppHandle, error: Option<String>) {
        let changed = {
            let mut state = self.state.lock().unwrap();
            std::mem::replace(&mut state.ring_error, error.clone()) != error
        };
        if changed {
            self.emit_state(handle);
        }
    }

    fn start_accounts(&self) {
        let cfg = self.cfg.lock().unwrap().clone();
        self.sync_accounts(&cfg);
        let Settings {
            capture,
            playback,
            mic_volume,
            speaker_volume,
            noise_suppression,
            ..
        } = cfg.settings;
        self.send(SipCommand::SetVolumes { mic: mic_volume, speaker: speaker_volume });
        self.send(SipCommand::SetNoiseSuppression(noise_suppression));
        // Selecting a device opens it: only when the user picked one, the Windows default needs nothing.
        if capture.is_some() || playback.is_some() {
            self.send(SipCommand::SetAudioDevices { capture, playback });
        }
        for a in &cfg.accounts {
            self.register(a, true);
        }
    }

    fn sync_accounts(&self, cfg: &Config) {
        let views = cfg.accounts.iter().filter(|a| a.enabled).map(|a| (a.key.clone(), label(a), a.is_default)).collect();
        self.state.lock().unwrap().set_accounts(views);
    }

    /// (Re)adds the account to the engine when `readd`, then (re)sends its BLF watch list. Nothing for a disabled account.
    fn register(&self, a: &Account, readd: bool) {
        if !a.enabled {
            return;
        }
        let extensions = watched_targets(&a.hotkeys);
        self.state.lock().unwrap().set_watched(&a.key, extensions.clone());
        if readd {
            let Some(password) = self.secrets.get(&a.key) else {
                return self.set_reg(&a.key, RegView::Failed(t("registration.missingPassword")));
            };
            if self.engine.lock().unwrap().is_none() {
                return self.set_reg(&a.key, RegView::Failed(t("errors.sipEngineUnavailable")));
            }
            // Orange until the first final answer; before the send, so the engine's own report always comes after.
            self.set_reg(&a.key, RegView::Registering);
            self.send(SipCommand::AddAccount {
                key: a.key.clone(),
                cfg: account_cfg(a),
                password,
            });
        }
        self.send(SipCommand::Watch { key: a.key.clone(), extensions });
    }

    fn set_reg(&self, key: &str, reg: RegView) {
        if let Some(view) = self.state.lock().unwrap().accounts.iter_mut().find(|v| v.key == key) {
            view.reg = reg;
        }
    }

    /// Clones the config, lets `f` change the clone, saves it, and only then keeps it.
    pub fn update_config<T>(&self, f: impl FnOnce(&mut Config) -> Result<T, String>) -> Result<T, String> {
        let mut cfg = self.cfg.lock().unwrap();
        let mut next = cfg.clone();
        let out = f(&mut next)?;
        store::save(&self.dir, &next).map_err(|e| {
            eprintln!("store: save failed: {e}");
            t("errors.saveConfig")
        })?;
        *cfg = next;
        Ok(out)
    }

    /// Like `update_config`, for the contacts.
    fn update_contacts<T>(&self, f: impl FnOnce(&mut Vec<Contact>) -> Result<T, String>) -> Result<T, String> {
        let mut book = self.contacts.lock().unwrap();
        if book.blocked {
            eprintln!("store: contacts.json could not be read; not overwriting it");
            return Err(t("errors.contactsUnreadable"));
        }
        let mut next = book.list.clone();
        let out = f(&mut next)?;
        store::save_contacts(&self.dir, &next).map_err(|e| {
            eprintln!("store: save contacts failed: {e}");
            t("errors.saveContacts")
        })?;
        book.list = next;
        Ok(out)
    }

    /// The local contacts, then those of the directories.
    pub fn all_contacts(&self) -> Vec<Contact> {
        self.contacts_where(|_| true)
    }

    fn contacts_where(&self, keep: impl Fn(&Contact) -> bool) -> Vec<Contact> {
        let mut contacts: Vec<Contact> = self.contacts.lock().unwrap().list.iter().filter(|c| keep(c)).cloned().collect();
        contacts.extend(self.copies.lock().unwrap().iter().flat_map(|c| &c.contacts).filter(|c| keep(c)).cloned());
        contacts
    }

    /// The calls of all accounts with their names of now, oldest first.
    pub fn history(&self) -> Vec<HistoryEntry> {
        let cfg = self.cfg.lock().unwrap().clone();
        let mut history = store::load_history(&self.dir);
        // Read again on each state event: only the contacts it can name are copied and indexed.
        let numbers: HashSet<String> = history.iter().map(|e| contacts::match_key(&e.remote)).collect();
        let contacts = self.contacts_where(|c| c.numbers().iter().any(|n| numbers.contains(&contacts::match_key(n))));
        name_history(&cfg, &contacts, &mut history);
        history
    }

    /// Adds the contact (blank or unknown id) or replaces it, keeping the account it was created on. Like the two below, gives `all_contacts`.
    pub fn save_contact(&self, contact: Contact) -> Result<Vec<Contact>, String> {
        if is_remote(&contact.id) {
            return Ok(self.all_contacts());
        }
        let mut contact = check_contact(contact)?;
        contact.directory.clear();
        if contact.id.trim().is_empty() {
            contact.id = uuid::Uuid::new_v4().to_string();
        }
        let accounts = account_keys(&self.cfg.lock().unwrap());
        self.update_contacts(|list| {
            match list.iter_mut().find(|c| c.id == contact.id) {
                Some(slot) => {
                    contact.key = slot.key.clone();
                    *slot = contact;
                }
                None if !accounts.contains(&contact.key) => return Err(t("errors.unknownAccount")),
                None => list.push(contact),
            }
            Ok(())
        })?;
        Ok(self.all_contacts())
    }

    pub fn delete_contacts(&self, ids: &HashSet<String>) -> Result<Vec<Contact>, String> {
        if ids.iter().all(|id| is_remote(id)) {
            return Ok(self.all_contacts());
        }
        self.update_contacts(|list| {
            list.retain(|c| !ids.contains(&c.id));
            Ok(())
        })?;
        Ok(self.all_contacts())
    }

    /// Merges the CSV file at `path` into the contacts the account `key` sees.
    pub fn import_contacts(&self, key: &str, path: &str) -> Result<ImportResult, String> {
        let cfg = self.cfg.lock().unwrap().clone();
        let accounts = account_keys(&cfg);
        if !accounts.iter().any(|a| a == key) {
            return Err(t("errors.unknownAccount"));
        }
        let bytes = std::fs::read(path).map_err(|e| {
            eprintln!("app: import contacts failed: {e}");
            t("errors.csvRead")
        })?;
        let (rows, skipped) = contacts::parse_csv(&bytes).ok_or_else(|| t("errors.csvColumns"))?;
        let (added, updated) = self.update_contacts(|list| Ok(contacts::merge(list, &scope(&cfg, &accounts, key), rows)))?;
        Ok(ImportResult {
            contacts: self.all_contacts(),
            added,
            updated,
            skipped,
        })
    }

    /// `password` None or blank keeps the stored one.
    pub fn save_account(&self, account: Account, password: Option<String>) -> Result<(), String> {
        let old = self.cfg.lock().unwrap().accounts.iter().find(|a| a.key == account.key).map(account_cfg);
        let password = password.filter(|p| !p.is_empty());
        let saved = self.update_config(|cfg| Ok(upsert_account(cfg, account)))?;
        // Only once the account is saved: no orphan secret, no new password for an unsaved account.
        let stored = match &password {
            Some(pw) => self.secrets.set(&saved.key, pw).map_err(secret_error),
            None => Ok(()),
        };
        let cfg = self.cfg.lock().unwrap().clone();
        self.sync_accounts(&cfg);
        self.register(&saved, needs_readd(old.as_ref(), &account_cfg(&saved), password.is_some() && stored.is_ok()));
        stored
    }

    /// An error about the contacts still leaves the account deleted.
    pub fn delete_account(&self, key: &str) -> Result<(), String> {
        self.update_config(|cfg| {
            if !cfg.accounts.iter().any(|a| a.key == key) {
                return Err(t("errors.unknownAccount"));
            }
            cfg.accounts.retain(|a| a.key != key);
            cfg.set_default(None);
            Ok(())
        })?;
        if let Err(e) = self.secrets.delete(key) {
            eprintln!("secrets: {e}");
        }
        // Its history is only shown under that account: it would stay in the file, unreachable.
        if let Err(e) = store::clear_history(&self.dir, key) {
            eprintln!("store: clear history of {key} failed: {e}");
        }
        self.send(SipCommand::RemoveAccount(key.into()));
        let cfg = self.cfg.lock().unwrap().clone();
        self.sync_accounts(&cfg);
        if cfg.settings.phonebook_per_account {
            // Reported: contacts left without an account show on every other one.
            self.update_contacts(|list| {
                list.retain(|c| c.key != key);
                Ok(())
            })?;
        }
        Ok(())
    }

    pub fn set_default_account(&self, key: &str) -> Result<(), String> {
        self.update_config(|cfg| {
            if !cfg.accounts.iter().any(|a| a.key == key) {
                return Err(t("errors.unknownAccount"));
            }
            cfg.set_default(Some(key));
            Ok(())
        })?;
        let cfg = self.cfg.lock().unwrap().clone();
        self.sync_accounts(&cfg);
        Ok(())
    }

    /// Disconnects the account (calls on it are cut) and hides it from the main window, or brings it back.
    pub fn set_account_enabled(&self, key: &str, on: bool) -> Result<(), String> {
        let account = self.update_config(|cfg| {
            let account = cfg.accounts.iter_mut().find(|a| a.key == key).ok_or_else(|| t("errors.unknownAccount"))?;
            account.enabled = on;
            let account = account.clone();
            cfg.set_default(None);
            Ok(account)
        })?;
        let cfg = self.cfg.lock().unwrap().clone();
        self.sync_accounts(&cfg);
        if on {
            self.register(&account, true);
        } else {
            self.send(SipCommand::RemoveAccount(key.into()));
        }
        Ok(())
    }

    /// `sip_port` applies at the next start, ring settings at the next ring. The saved `autostart` is always the one actually
    /// applied to the Run entry. A new custom ringtone is refused when it cannot be decoded.
    /// Volumes heard at once while a slider moves; levels are clamped by the engine and `Ringer`, nothing is saved.
    pub fn preview_volumes(&self, mic: u16, speaker: u16, ring: u16) {
        self.send(SipCommand::SetVolumes { mic, speaker });
        self.ringer.set_volume(ring);
    }

    pub fn save_settings(&self, mut settings: Settings) -> Result<(), String> {
        let old = self.cfg.lock().unwrap().settings.clone();
        settings.clamp_volumes();
        if settings.ringtone != old.ringtone {
            if let Some(path) = &settings.ringtone {
                crate::ring::read_tone(path).map_err(|e| t_args("errors.ringtoneRefused", &[("reason", &e)]))?;
            }
        }
        let mut autostart = Ok(());
        if settings.autostart != old.autostart {
            autostart = crate::autostart::set_autostart(settings.autostart);
            if autostart.is_err() {
                settings.autostart = old.autostart;
            }
        }
        let saved = self.update_config(|cfg| {
            cfg.settings = settings.clone();
            Ok(())
        });
        if saved.is_err() && settings.autostart != old.autostart {
            // Put the Run entry back so it matches the config still on disk.
            let _ = crate::autostart::set_autostart(old.autostart);
        }
        saved?;
        if settings.ringtone != old.ringtone {
            // The previous file's error no longer applies; the next ring reports on the new one.
            self.state.lock().unwrap().ring_error = None;
        }
        if (settings.mic_volume, settings.speaker_volume) != (old.mic_volume, old.speaker_volume) {
            self.send(SipCommand::SetVolumes {
                mic: settings.mic_volume,
                speaker: settings.speaker_volume,
            });
        }
        if settings.language != old.language {
            self.state.lock().unwrap().locale = crate::i18n::set_language(&settings.language).into();
        }
        if settings.noise_suppression != old.noise_suppression {
            self.send(SipCommand::SetNoiseSuppression(settings.noise_suppression));
        }
        if (&settings.capture, &settings.playback) != (&old.capture, &old.playback) {
            self.send(SipCommand::SetAudioDevices {
                capture: settings.capture,
                playback: settings.playback,
            });
        }
        autostart
    }
}

/// Logs why Credential Manager refused a password, and gives the text for the user.
pub fn secret_error(e: String) -> String {
    eprintln!("secrets: {e}");
    t("errors.savePassword")
}

fn label(a: &Account) -> String {
    if a.display_name.trim().is_empty() {
        a.extension.clone()
    } else {
        a.display_name.clone()
    }
}

fn account_cfg(a: &Account) -> AccountCfg {
    AccountCfg {
        display_name: a.display_name.clone(),
        extension: a.extension.clone(),
        auth_user: a.auth_user.clone().filter(|u| !u.trim().is_empty()),
        server: a.server.clone(),
    }
}

/// The account `dial` uses: the given one, else the default one.
pub fn resolve_key(cfg: &Config, key: Option<String>) -> Option<String> {
    key.or_else(|| cfg.accounts.iter().find(|a| a.is_default).map(|a| a.key.clone()))
}

/// Re-adding an account restarts its registration (and drops calls on it): only for a new account, a new password or a changed SIP setting.
fn needs_readd(old: Option<&AccountCfg>, new: &AccountCfg, password_changed: bool) -> bool {
    password_changed || old != Some(new)
}

/// Adds or replaces `account` (a blank key gets a new one); returns it as stored.
fn upsert_account(cfg: &mut Config, mut account: Account) -> Account {
    if account.key.trim().is_empty() {
        account.key = uuid::Uuid::new_v4().to_string();
    }
    match cfg.accounts.iter_mut().find(|a| a.key == account.key) {
        Some(slot) => *slot = account.clone(),
        None => cfg.accounts.push(account.clone()),
    }
    cfg.set_default(account.is_default.then_some(account.key.as_str()));
    cfg.accounts.iter().find(|a| a.key == account.key).cloned().unwrap_or(account)
}

/// Targets to subscribe to: supervised extensions and feature codes with a state.
pub fn watched_targets(hotkeys: &[Hotkey]) -> Vec<String> {
    hotkeys.iter().filter(|e| e.kind.watched()).map(|e| e.target.trim().to_string()).filter(|e| !e.is_empty()).collect()
}

/// True when the local addresses differ from the previous sample (the first sample only records).
pub fn network_changed(last: &mut Option<Vec<IpAddr>>, now: Vec<IpAddr>) -> bool {
    let changed = last.as_ref().is_some_and(|l| *l != now);
    *last = Some(now);
    changed
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn run_events(handle: AppHandle, rx: Receiver<SipEvent>) {
    for ev in rx {
        let app = handle.state::<App>();
        // Read before the state lock, one after the other: the locks are never held together.
        let names = matches!(ev, SipEvent::Incoming { .. } | SipEvent::Outgoing { .. }).then(|| {
            let cfg = app.cfg.lock().unwrap().clone();
            (cfg, app.all_contacts())
        });
        let (effects, ringing) = {
            let mut state = app.state.lock().unwrap();
            let effects = state.apply(&ev, now_ms());
            if let (SipEvent::Incoming { call, .. } | SipEvent::Outgoing { call, .. }, Some((cfg, contacts))) = (&ev, &names) {
                if let Some(c) = state.find_call(*call) {
                    if let Some(name) = call_name(cfg, contacts, &c.key, &c.remote) {
                        c.name = name;
                    }
                }
            }
            (effects, state.calls.first().map(|c| c.name.clone()).unwrap_or_default())
        };
        for effect in effects {
            match effect {
                Effect::Ring => {
                    let show = {
                        let cfg = app.cfg.lock().unwrap();
                        app.ringer.ring(&cfg.settings);
                        cfg.settings.show_on_call
                    };
                    if let Err(e) = handle
                        .notification()
                        .builder()
                        .title("Voxophone")
                        .body(if ringing.is_empty() { t("notifications.incomingCall") } else { t_args("notifications.callFrom", &[("name", &ringing)]) })
                        .show()
                    {
                        eprintln!("app: notification failed: {e}");
                    }
                    if show {
                        tray::show_window(&handle);
                    }
                }
                Effect::StopRing => app.ringer.stop(),
                Effect::Busy => app.ringer.busy(&app.cfg.lock().unwrap().settings),
                Effect::HangUp => app.ringer.hang_up(&app.cfg.lock().unwrap().settings),
                // The engine already plays the beep.
                Effect::WaitingBeep => {}
                Effect::History(entry) => app.record(entry),
            }
        }
        app.emit_state(&handle);
    }
}

/// True when a hotkey of the entry's account keeps calls with its target out of the history.
pub fn hidden_from_history(accounts: &[Account], entry: &HistoryEntry) -> bool {
    accounts.iter().filter(|a| a.key == entry.key).flat_map(|a| &a.hotkeys).any(|h| !h.in_history && h.target == entry.remote)
}

/// The label of a hotkey of the account aimed at `number`, for a call with no display name (the SIP name is only the number).
pub fn hotkey_name(accounts: &[Account], key: &str, number: &str) -> Option<String> {
    let hotkeys = accounts.iter().filter(|a| a.key == key).flat_map(|a| &a.hotkeys);
    hotkeys.filter(|h| h.kind != HotkeyKind::Separator && h.target.trim() == number).map(|h| h.name.trim()).find(|n| !n.is_empty()).map(String::from)
}

fn account_keys(cfg: &Config) -> Vec<String> {
    cfg.accounts.iter().map(|a| a.key.clone()).collect()
}

/// What the account `key` sees; `accounts` = `account_keys`.
fn scope<'a>(cfg: &'a Config, accounts: &'a [String], key: &'a str) -> Scope<'a> {
    Scope {
        key,
        accounts,
        per_account: cfg.settings.phonebook_per_account,
        directories: cfg.accounts.iter().find(|a| a.key == key).map_or(&[], |a| &a.directories),
    }
}

/// The name shown for a call of the account with `number`: a hotkey label, else a contact. None keeps the caller's own name.
pub fn call_name(cfg: &Config, contacts: &[Contact], key: &str, number: &str) -> Option<String> {
    hotkey_name(&cfg.accounts, key, number).or_else(|| contacts::contact_name(contacts, &scope(cfg, &account_keys(cfg), key), cfg.settings.names_start_with, number))
}

/// Names the entries when read, in the order of `call_name`: hotkeys and contacts may have changed since the call.
/// Voicemail calls keep their own name (older entries were saved without it).
pub fn name_history(cfg: &Config, contacts: &[Contact], history: &mut [HistoryEntry]) {
    let accounts = account_keys(cfg);
    let mut names = HashMap::new();
    for e in history {
        if is_voicemail(&cfg.accounts, e) {
            e.name = t("recents.voicemail");
        } else if let Some(label) = hotkey_name(&cfg.accounts, &e.key, &e.remote) {
            e.name = label;
        } else {
            let index = names.entry(e.key.clone()).or_insert_with(|| contacts::name_index(contacts, &scope(cfg, &accounts, &e.key), cfg.settings.names_start_with));
            if let Some(name) = index.get(&contacts::match_key(&e.remote)) {
                e.name = name.clone();
            }
        }
    }
}

/// True for the id of a directory contact (`<directory>:<index>`), even gone since: the ids of local ones are UUIDs.
fn is_remote(id: &str) -> bool {
    id.contains(':')
}

/// The contact with trimmed texts and dialable numbers, or why it is refused.
fn check_contact(mut c: Contact) -> Result<Contact, String> {
    c.first_name = c.first_name.trim().into();
    c.last_name = c.last_name.trim().into();
    c.company = c.company.trim().into();
    if c.first_name.is_empty() && c.last_name.is_empty() {
        return Err(t("errors.contactName"));
    }
    for n in [&mut c.internal, &mut c.landline, &mut c.mobile] {
        let clean = contacts::clean_number(n);
        if clean.is_empty() && !n.trim().is_empty() {
            return Err(t_args("errors.contactNumberInvalid", &[("number", n.trim())]));
        }
        *n = clean;
    }
    if c.internal.is_empty() && c.landline.is_empty() && c.mobile.is_empty() {
        return Err(t("errors.contactNumber"));
    }
    Ok(c)
}

/// True for an outgoing call to the voicemail number of the entry's account (what the voicemail button dials).
pub fn is_voicemail(accounts: &[Account], entry: &HistoryEntry) -> bool {
    !entry.incoming && accounts.iter().any(|a| a.key == entry.key && entry.remote == voicemail_number(a))
}

/// The account's voicemail number, `*97` when unset.
pub fn voicemail_number(a: &Account) -> &str {
    let n = a.voicemail_number.trim();
    if n.is_empty() {
        "*97"
    } else {
        n
    }
}

/// Local address used to reach each account server; no packet is sent (UDP connect only picks a route).
fn local_ips(servers: &[String]) -> Vec<IpAddr> {
    let mut ips: Vec<IpAddr> = servers
        .iter()
        .filter_map(|server| {
            // shortcut: IPv6 literals are parsed as host:port, fine while servers are IPv4; upgrade if an IPv6 PBX appears
            let target = if server.contains(':') { server.clone() } else { format!("{server}:5060") };
            let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
            sock.connect(target).ok()?;
            Some(sock.local_addr().ok()?.ip())
        })
        .collect();
    ips.sort();
    ips.dedup();
    ips
}

/// Sleep/resume or a network switch changes the local address: PJSIP must re-register from the new one, and the directories may be reachable again.
fn run_watchdog(handle: AppHandle) {
    let mut last = None;
    loop {
        let app = handle.state::<App>();
        let servers: Vec<String> = app.cfg.lock().unwrap().accounts.iter().map(|a| a.server.clone()).collect();
        if network_changed(&mut last, local_ips(&servers)) {
            app.send(SipCommand::NetworkChanged);
            app.want_all();
            app.emit_state(&handle);
        }
        std::thread::sleep(WATCHDOG_PERIOD);
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::model::contacts::NamePart;
    use crate::store::MemSecrets;

    fn entry(target: &str, position: u32) -> Hotkey {
        Hotkey::blf(target, "", position)
    }

    pub fn cfg() -> Config {
        let mut a = Account::new("A", "101");
        let mut b = Account::new("B", "102");
        a.key = "a".into();
        b.key = "b".into();
        b.is_default = true;
        Config { accounts: vec![a, b], ..Config::default() }
    }

    #[test]
    fn hotkey_names_a_call_to_its_target() {
        let mut c = cfg();
        let mut sep = Hotkey::blf("", "Équipe", 2);
        sep.kind = HotkeyKind::Separator;
        c.accounts[0].hotkeys = vec![Hotkey::blf("9902", "Lionel", 0), entry("20", 1), sep];
        assert_eq!(hotkey_name(&c.accounts, "a", "9902").as_deref(), Some("Lionel"));
        assert_eq!(hotkey_name(&c.accounts, "a", "20"), None, "no label");
        assert_eq!(hotkey_name(&c.accounts, "b", "9902"), None, "other account");
        assert_eq!(hotkey_name(&c.accounts, "a", ""), None, "separator");
    }

    #[test]
    fn hotkey_can_keep_its_calls_out_of_the_history() {
        let mut c = cfg();
        let mut dnd = entry("*76101", 0);
        dnd.in_history = false;
        c.accounts[0].hotkeys = vec![dnd, entry("20", 1)];
        let call = |key: &str, remote: &str| HistoryEntry {
            key: key.into(),
            remote: remote.into(),
            name: String::new(),
            incoming: false,
            answered: true,
            at_ms: 0,
            duration_s: 0,
            busy: false,
        };
        assert!(hidden_from_history(&c.accounts, &call("a", "*76101")));
        assert!(!hidden_from_history(&c.accounts, &call("a", "20")));
        // Only the account that owns the hotkey.
        assert!(!hidden_from_history(&c.accounts, &call("b", "*76101")));
    }

    #[test]
    fn voicemail_calls_are_recognised() {
        let mut c = cfg();
        c.accounts[1].voicemail_number = " ".into();
        let entry = |key: &str, remote: &str, incoming: bool| HistoryEntry {
            key: key.into(),
            remote: remote.into(),
            name: String::new(),
            incoming,
            answered: true,
            at_ms: 0,
            duration_s: 0,
            busy: false,
        };
        assert!(is_voicemail(&c.accounts, &entry("a", "*97", false)));
        assert!(is_voicemail(&c.accounts, &entry("b", "*97", false)), "unset number falls back to *97");
        assert!(!is_voicemail(&c.accounts, &entry("a", "*97", true)));
        assert!(!is_voicemail(&c.accounts, &entry("a", "20", false)));
    }

    #[test]
    fn dial_uses_default_account_when_none_given() {
        assert_eq!(resolve_key(&cfg(), None).as_deref(), Some("b"));
        assert_eq!(resolve_key(&cfg(), Some("a".into())).as_deref(), Some("a"));
        assert_eq!(resolve_key(&Config::default(), None), None);
    }

    pub fn app(c: Config) -> (App, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let secrets = MemSecrets::default();
        secrets.set("a", "old").unwrap();
        let app = App {
            engine: Mutex::new(None),
            state: Mutex::default(),
            cfg: Mutex::new(c),
            contacts: Mutex::default(),
            copies: Mutex::default(),
            updates: Mutex::default(),
            wake: channel().0,
            dir: dir.path().into(),
            secrets: Box::new(secrets),
            ringer: Ringer::start(|_| {}),
        };
        (app, dir)
    }

    #[test]
    fn save_account_with_none_password_keeps_secret() {
        let (app, _dir) = app(cfg());
        let mut a = cfg().accounts[0].clone();
        a.display_name = "A2".into();
        app.save_account(a.clone(), None).unwrap();
        assert_eq!(app.secrets.get("a").as_deref(), Some("old"));
        assert_eq!(app.cfg.lock().unwrap().accounts[0].display_name, "A2");
        assert_eq!(store::load(&app.dir).accounts[0].display_name, "A2");
        app.save_account(a.clone(), Some(String::new())).unwrap();
        assert_eq!(app.secrets.get("a").as_deref(), Some("old"));
        app.save_account(a, Some("new".into())).unwrap();
        assert_eq!(app.secrets.get("a").as_deref(), Some("new"));
        assert_eq!(app.cfg.lock().unwrap().accounts.len(), 2);
    }

    #[test]
    fn failed_save_writes_no_secret() {
        let (app, _dir) = app(Config { save_blocked: true, ..cfg() });
        let mut n = Account::new("C", "103");
        n.key = "c".into();
        assert_eq!(app.save_account(n, Some("pw".into())), Err(t("errors.saveConfig")));
        assert_eq!(app.secrets.get("c"), None);
        assert_eq!(app.cfg.lock().unwrap().accounts.len(), 2);
    }

    #[test]
    fn new_account_shows_registering_until_answered() {
        let (tx, _rx) = channel();
        let engine = SipEngine::start_with(Box::new(crate::sip::fake::FakeShim::default()), 0, tx).unwrap();
        let (app, _dir) = app(cfg());
        *app.engine.lock().unwrap() = Some(engine);
        let mut n = Account::new("C", "103");
        n.key = "c".into();
        app.save_account(n, Some("pw".into())).unwrap();
        let reg = app.state.lock().unwrap().accounts.iter().find(|a| a.key == "c").map(|a| a.reg.clone());
        assert_eq!(reg, Some(RegView::Registering));
    }

    #[test]
    fn volumes_sent_at_start_and_on_change() {
        let fake = crate::sip::fake::FakeShim::default();
        let log = fake.calls.clone();
        let (tx, _rx) = channel();
        let (app, _dir) = app(Config { accounts: vec![], ..cfg() });
        *app.engine.lock().unwrap() = Some(SipEngine::start_with(Box::new(fake), 0, tx).unwrap());
        app.start_accounts();
        let mut s = app.cfg.lock().unwrap().settings.clone();
        s.ring_volume = 50;
        app.save_settings(s.clone()).unwrap(); // ring only: nothing for the engine
        s.mic_volume = 150;
        s.speaker_volume = 999;
        app.save_settings(s).unwrap();
        assert_eq!(app.cfg.lock().unwrap().settings.speaker_volume, 200);
        app.engine.lock().unwrap().take().unwrap().shutdown();
        let levels: Vec<String> = log.lock().unwrap().iter().filter(|c| c.starts_with("levels")).cloned().collect();
        assert_eq!(levels, ["levels 1 1", "levels 1.5 2"]);
    }

    #[test]
    fn noise_suppression_sent_at_start_and_on_change() {
        let fake = crate::sip::fake::FakeShim::default();
        let log = fake.calls.clone();
        let (tx, _rx) = channel();
        let (app, _dir) = app(Config { accounts: vec![], ..cfg() });
        *app.engine.lock().unwrap() = Some(SipEngine::start_with(Box::new(fake), 0, tx).unwrap());
        app.start_accounts();
        let mut s = app.cfg.lock().unwrap().settings.clone();
        s.ring_volume = 50;
        app.save_settings(s.clone()).unwrap(); // unchanged: nothing for the shim
        s.noise_suppression = false;
        app.save_settings(s).unwrap();
        app.engine.lock().unwrap().take().unwrap().shutdown();
        let denoise: Vec<String> = log.lock().unwrap().iter().filter(|c| c.starts_with("denoise")).cloned().collect();
        assert_eq!(denoise, ["denoise true", "denoise false"]);
    }

    #[test]
    fn delete_unknown_account_is_refused() {
        let (app, _dir) = app(cfg());
        assert_eq!(app.delete_account("zz"), Err("Compte inconnu".to_string()));
        assert!(!app.dir.join("accounts.json").exists());
        app.delete_account("a").unwrap();
        assert_eq!(app.secrets.get("a"), None);
        assert_eq!(store::load(&app.dir).accounts.len(), 1);
    }

    #[test]
    fn autostart_failure_still_saves_other_settings() {
        // Debug builds refuse to touch the Run entry, so the toggle fails here without side effects.
        let (app, _dir) = app(cfg());
        let settings = Settings {
            autostart: true,
            capture: Some("mic".into()),
            ..Settings::default()
        };
        assert!(app.save_settings(settings).is_err());
        let saved = store::load(&app.dir).settings;
        assert!(!saved.autostart);
        assert_eq!(saved.capture.as_deref(), Some("mic"));
    }

    #[test]
    fn readd_only_when_sip_side_changes() {
        let a = account_cfg(&cfg().accounts[0]);
        assert!(needs_readd(None, &a, false));
        assert!(!needs_readd(Some(&a), &a, false));
        assert!(needs_readd(Some(&a), &a, true));
        let moved = AccountCfg { server: "10.0.0.1".into(), ..a.clone() };
        assert!(needs_readd(Some(&a), &moved, false));
        // A BLF-only edit leaves the AccountCfg as is.
        let mut blf = cfg().accounts[0].clone();
        blf.hotkeys = vec![entry("9902", 0)];
        assert!(!needs_readd(Some(&a), &account_cfg(&blf), false));
    }

    #[test]
    fn new_default_account_takes_over() {
        let mut c = cfg();
        let mut n = Account::new("C", "103");
        n.key = String::new();
        n.is_default = true;
        let saved = upsert_account(&mut c, n);
        assert!(!saved.key.is_empty());
        let defaults: Vec<_> = c.accounts.iter().map(|a| a.is_default).collect();
        assert_eq!(defaults, [false, false, true]);
        // Clearing the flag on the only default still leaves one.
        let mut off = c.accounts[2].clone();
        off.is_default = false;
        upsert_account(&mut c, off);
        assert_eq!(c.accounts.iter().filter(|a| a.is_default).count(), 1);
    }

    #[test]
    fn set_default_keeps_exactly_one() {
        let mut c = cfg();
        c.set_default(Some("a"));
        assert!(c.accounts[0].is_default && !c.accounts[1].is_default);
        c.accounts.remove(0);
        c.set_default(None);
        assert!(c.accounts[0].is_default);
    }

    #[test]
    fn disabled_account_is_disconnected_and_hidden() {
        let fake = crate::sip::fake::FakeShim::default();
        let log = fake.calls.clone();
        let (tx, _rx) = channel();
        let (app, _dir) = app(cfg());
        *app.engine.lock().unwrap() = Some(SipEngine::start_with(Box::new(fake), 0, tx).unwrap());
        app.secrets.set("b", "pw").unwrap();
        app.start_accounts();
        let shown = || app.state.lock().unwrap().accounts.iter().map(|a| (a.key.clone(), a.is_default)).collect::<Vec<_>>();
        let default = || app.cfg.lock().unwrap().accounts.iter().map(|a| a.is_default).collect::<Vec<_>>();
        app.set_account_enabled("b", false).unwrap();
        assert_eq!(shown(), [("a".to_string(), true)], "the default moves to an enabled account");
        assert!(!store::load(&app.dir).accounts[1].enabled);
        assert_eq!(app.secrets.get("b").as_deref(), Some("pw"));
        // Neither an edit nor a restart connects it, nor can it be the default.
        let b = app.cfg.lock().unwrap().accounts[1].clone();
        app.save_account(
            Account {
                display_name: "B2".into(),
                is_default: true,
                ..b
            },
            Some("new".into()),
        )
        .unwrap();
        app.start_accounts();
        app.set_default_account("b").unwrap();
        assert_eq!(default(), [true, false]);
        app.set_account_enabled("a", false).unwrap();
        assert!(shown().is_empty());
        assert_eq!(default(), [false, false]);
        assert_eq!(resolve_key(&app.cfg.lock().unwrap(), None), None);
        app.set_account_enabled("b", true).unwrap();
        assert_eq!(shown(), [("b".to_string(), true)]);
        assert_eq!(app.state.lock().unwrap().accounts[0].reg, RegView::Registering);
        assert_eq!(app.set_account_enabled("zz", true), Err(t("errors.unknownAccount")));
        app.engine.lock().unwrap().take().unwrap().shutdown();
        let b: Vec<String> = log.lock().unwrap().iter().filter(|c| ["add 102", "remove 2"].contains(&c.as_str())).cloned().collect();
        assert_eq!(b, ["add 102", "remove 2", "add 102"]);
    }

    #[test]
    fn blf_entries_send_watched_targets() {
        let code = Hotkey { kind: HotkeyKind::Code, ..entry("*76", 2) };
        let speed = Hotkey { kind: HotkeyKind::SpeedDial, ..entry("*46", 3) };
        let title = Hotkey { kind: HotkeyKind::Separator, ..entry("", 4) };
        let blf = vec![entry("9902", 0), entry("9903", 5), entry(" ", 1), code, speed, title];
        assert_eq!(watched_targets(&blf), ["9902", "9903", "*76"]);
    }

    pub fn contact(id: &str, key: &str, name: &str, mobile: &str) -> Contact {
        Contact {
            id: id.into(),
            key: key.into(),
            last_name: name.into(),
            mobile: mobile.into(),
            ..Contact::default()
        }
    }

    #[test]
    fn contact_is_checked_and_cleaned() {
        let typed = Contact {
            company: " ACME ".into(),
            landline: " ".into(),
            ..contact("1", "a", " Anne ", "021 123")
        };
        let want = Contact {
            company: "ACME".into(),
            ..contact("1", "a", "Anne", "021123")
        };
        assert_eq!(check_contact(typed), Ok(want));
        assert_eq!(check_contact(contact("", "a", " ", "20")), Err(t("errors.contactName")));
        assert_eq!(check_contact(contact("", "a", "Anne", " ")), Err(t("errors.contactNumber")));
        assert_eq!(check_contact(contact("", "a", "Anne", "abc")), Err(t_args("errors.contactNumberInvalid", &[("number", "abc")])));
    }

    #[test]
    fn call_name_prefers_hotkey_then_contact() {
        let mut c = cfg();
        c.accounts[0].hotkeys = vec![Hotkey::blf("20", "Accueil", 0)];
        let contacts = [contact("1", "a", "Anne", "20"), contact("2", "a", "Bob", "21"), contact("3", "b", "Carl", "22")];
        assert_eq!(call_name(&c, &contacts, "a", "20").as_deref(), Some("Accueil"));
        assert_eq!(call_name(&c, &contacts, "a", "21").as_deref(), Some("Bob"));
        assert_eq!(call_name(&c, &contacts, "a", "22"), None);
        assert_eq!(call_name(&c, &contacts, "a", ""), None);
        c.settings.phonebook_per_account = false;
        assert_eq!(call_name(&c, &contacts, "a", "22").as_deref(), Some("Carl"));
        let split = Contact {
            first_name: "Anne".into(),
            ..contact("4", "a", "Dupont", "23")
        };
        assert_eq!(call_name(&c, std::slice::from_ref(&split), "a", "23").as_deref(), Some("Anne Dupont"));
        c.settings.names_start_with = NamePart::Last;
        assert_eq!(call_name(&c, &[split], "a", "23").as_deref(), Some("Dupont Anne"));
    }

    #[test]
    fn history_takes_contact_names() {
        let mut c = cfg();
        c.accounts[0].hotkeys = vec![Hotkey::blf("20", "Accueil", 0)];
        let contacts = [contact("1", "a", "Anne", "20"), contact("2", "a", "Bob", "21"), contact("3", "a", "Box", "*97")];
        let mut history: Vec<_> = ["20", "21", "22", "*97"]
            .iter()
            .map(|remote| HistoryEntry {
                key: "a".into(),
                remote: (*remote).into(),
                name: "saved".into(),
                incoming: false,
                answered: true,
                at_ms: 0,
                duration_s: 0,
                busy: false,
            })
            .collect();
        name_history(&c, &contacts, &mut history);
        let names: Vec<_> = history.iter().map(|e| e.name.clone()).collect();
        assert_eq!(names, ["Accueil".to_string(), "Bob".into(), "saved".into(), t("recents.voicemail")]);
    }

    #[test]
    fn contacts_are_added_edited_and_deleted() {
        let (app, _dir) = app(cfg());
        let id = app.save_contact(contact(" ", "a", "Anne", "20")).unwrap()[0].id.clone();
        assert!(!id.trim().is_empty());
        // An edit keeps the account the contact was created on.
        let list = app.save_contact(contact(&id, "b", "Anne B", "21")).unwrap();
        assert_eq!(list, [contact(&id, "a", "Anne B", "21")]);
        // Deleted meanwhile: added back rather than lost.
        assert_eq!(app.save_contact(contact("gone", "b", "Bob", "22")).unwrap().len(), 2);
        assert_eq!(app.save_contact(contact("", "zz", "Carl", "23")), Err(t("errors.unknownAccount")));
        let list = app.delete_contacts(&HashSet::from([id])).unwrap();
        assert_eq!(list, [contact("gone", "b", "Bob", "22")]);
        assert_eq!(store::load_contacts(&app.dir), (list, false));
    }

    #[test]
    fn several_contacts_are_deleted_at_once() {
        let (app, _dir) = app(cfg());
        app.contacts.lock().unwrap().list = vec![contact("1", "a", "Anne", "20"), contact("2", "a", "Bob", "21"), contact("3", "b", "Carl", "22")];
        let ids = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<HashSet<_>>();
        assert_eq!(app.delete_contacts(&ids(&["1", "3", "gone", "d:0"])).unwrap(), [contact("2", "a", "Bob", "21")]);
        assert_eq!(store::load_contacts(&app.dir).0, [contact("2", "a", "Bob", "21")]);
    }

    #[test]
    fn contact_of_a_deleted_account_can_be_edited() {
        let (app, _dir) = app(cfg());
        app.contacts.lock().unwrap().list = vec![contact("1", "gone", "Old", "20")];
        assert_eq!(app.save_contact(contact("1", "gone", "New", "20")).unwrap(), [contact("1", "gone", "New", "20")]);
    }

    #[test]
    fn unsaved_contacts_are_not_kept() {
        let (app, _dir) = app(cfg());
        app.contacts.lock().unwrap().blocked = true;
        assert_eq!(app.save_contact(contact("", "a", "Anne", "20")), Err(t("errors.contactsUnreadable")));
        assert!(!app.dir.join("contacts.json").exists());
        app.contacts.lock().unwrap().blocked = false;
        std::fs::create_dir(app.dir.join("contacts.json")).unwrap();
        assert_eq!(app.save_contact(contact("", "a", "Anne", "20")), Err(t("errors.saveContacts")));
        assert!(app.contacts.lock().unwrap().list.is_empty());
    }

    #[test]
    fn imports_a_csv_on_the_account() {
        let (app, _dir) = app(cfg());
        app.contacts.lock().unwrap().list = vec![contact("1", "a", "Anne", "20"), contact("2", "b", "Bob", "21")];
        let path = app.dir.join("in.csv");
        let file = path.to_str().unwrap();
        std::fs::write(&path, "Nom;Mobile\nAnne;30\nBob;31\nVide;\n").unwrap();
        let r = app.import_contacts("a", file).unwrap();
        assert_eq!((r.added, r.updated, r.skipped, r.contacts.len()), (1, 1, 1, 3));
        assert_eq!((r.contacts[0].mobile.as_str(), r.contacts[1].mobile.as_str(), r.contacts[2].key.as_str()), ("30", "21", "a"));
        assert_eq!(store::load_contacts(&app.dir).0, r.contacts);
        assert_eq!(app.import_contacts("zz", file).err(), Some(t("errors.unknownAccount")));
        std::fs::write(&path, "Anne;30\n").unwrap();
        assert_eq!(app.import_contacts("a", file).err(), Some(t("errors.csvColumns")));
        std::fs::remove_file(&path).unwrap();
        assert_eq!(app.import_contacts("a", file).err(), Some(t("errors.csvRead")));
    }

    #[test]
    fn deleting_an_account_drops_its_contacts_unless_shared() {
        for (per_account, left) in [(true, 1), (false, 2)] {
            let mut c = cfg();
            c.settings.phonebook_per_account = per_account;
            let (app, _dir) = app(c);
            app.contacts.lock().unwrap().list = vec![contact("1", "a", "Anne", "20"), contact("2", "b", "Bob", "21")];
            app.delete_account("a").unwrap();
            assert_eq!(app.contacts.lock().unwrap().list.len(), left);
        }
    }

    #[test]
    fn account_is_deleted_even_when_its_contacts_cannot_be() {
        let (app, _dir) = app(cfg());
        app.sync_accounts(&cfg());
        app.contacts.lock().unwrap().blocked = true;
        assert_eq!(app.delete_account("a"), Err(t("errors.contactsUnreadable")));
        assert_eq!(store::load(&app.dir).accounts.len(), 1);
        assert_eq!(app.state.lock().unwrap().accounts.len(), 1);
    }

    #[test]
    fn network_change_detection() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let mut last = None;
        assert!(!network_changed(&mut last, vec![ip("10.0.0.2")]));
        assert!(!network_changed(&mut last, vec![ip("10.0.0.2")]));
        assert!(network_changed(&mut last, vec![ip("10.0.0.3")]));
        assert!(network_changed(&mut last, vec![]));
        assert!(network_changed(&mut last, vec![ip("10.0.0.3")]));
    }
}
