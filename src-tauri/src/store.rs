//! Accounts, settings, call history and contacts as JSON in the app data dir; passwords only in Windows Credential Manager.
use crate::model::contacts::{Contact, NamePart};
use crate::model::state::HistoryEntry;
use serde::{de::DeserializeOwned, Deserialize, Deserializer, Serialize};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const CONFIG_FILE: &str = "accounts.json";
const HISTORY_FILE: &str = "history.json";
const CONTACTS_FILE: &str = "contacts.json";
const DIRECTORIES_FILE: &str = "directories.json";
const HISTORY_MAX: usize = 200;

/// Missing fields take `Account::new` defaults: a field added later must not send an older accounts.json to `.bak`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Account {
    pub key: String,
    pub display_name: String,
    pub extension: String,
    pub auth_user: Option<String>,
    pub server: String,
    pub pickup_prefix: String,
    /// Dialed by the voicemail button (`*97` = the caller's own box on FreePBX).
    pub voicemail_number: String,
    /// Buttons of the account's grid (BLF-supervised extensions). Stored as `blf` before.
    #[serde(alias = "blf", deserialize_with = "hotkeys_compat")]
    pub hotkeys: Vec<Hotkey>,
    pub is_default: bool,
    /// Off: not registered and hidden from the main window; everything it has is kept.
    pub enabled: bool,
    /// Ids of the directories whose contacts this account sees.
    pub directories: Vec<String>,
}

/// A button of the account's 4-column grid, at its cell (row-major, 0-based; gaps allowed).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Hotkey {
    #[serde(default)]
    pub kind: HotkeyKind,
    /// Extension (Blf), number or feature code (SpeedDial, Code); empty for a Separator.
    #[serde(alias = "extension")]
    pub target: String,
    /// Label; the title of a Separator.
    #[serde(default)]
    pub name: String,
    pub position: u32,
    /// What a SpeedDial does during a call.
    #[serde(default)]
    pub in_call: InCall,
    /// The tile shows the target next to the name (always when there is no name).
    #[serde(default = "yes")]
    pub show_target: bool,
    /// Calls to or from the target go to the history.
    #[serde(default = "yes")]
    pub in_history: bool,
}

impl Hotkey {
    /// A supervised extension with the defaults of the other fields.
    pub fn blf(target: &str, name: &str, position: u32) -> Hotkey {
        Hotkey {
            kind: HotkeyKind::Blf,
            target: target.into(),
            name: name.into(),
            position,
            in_call: InCall::Nothing,
            show_target: true,
            in_history: true,
        }
    }
}

fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub enum HotkeyKind {
    /// Supervised extension: state, call, pickup, transfer target.
    #[default]
    Blf,
    /// Dials a number or a feature code, no state.
    SpeedDial,
    /// Dials a feature code and shows the state FreePBX publishes for it (DND, day/night...).
    Code,
    /// A title cell.
    Separator,
}

impl HotkeyKind {
    /// Kinds whose target gets a dialog subscription.
    pub fn watched(self) -> bool {
        matches!(self, HotkeyKind::Blf | HotkeyKind::Code)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub enum InCall {
    Transfer,
    Dtmf,
    /// The button is disabled during a call.
    #[default]
    #[serde(rename = "none")]
    Nothing,
}

/// Reads both formats: entries, and the older "<ext>|<name>" strings (placed in list order).
fn hotkeys_compat<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Hotkey>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Old(String),
        New(Hotkey),
    }
    let raw = Vec::<Raw>::deserialize(d)?;
    Ok(raw
        .into_iter()
        .enumerate()
        .map(|(i, r)| match r {
            Raw::New(e) => e,
            Raw::Old(s) => {
                let (ext, name) = s.split_once('|').unwrap_or((&s, ""));
                Hotkey::blf(ext.trim(), name.trim(), i as u32)
            }
        })
        .collect())
}

impl Default for Account {
    fn default() -> Account {
        Account::new("", "")
    }
}

impl Account {
    pub fn new(display_name: &str, extension: &str) -> Account {
        Account {
            key: uuid::Uuid::new_v4().to_string(),
            display_name: display_name.into(),
            extension: extension.into(),
            auth_user: None,
            server: "198.51.100.250".into(),
            pickup_prefix: "**".into(),
            voicemail_number: "*97".into(),
            hotkeys: Vec::new(),
            is_default: false,
            enabled: true,
            directories: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub autostart: bool,
    /// Closing the main window leaves Voxophone in the tray (calls still ring); false quits.
    pub keep_in_tray: bool,
    /// An incoming call brings the main window to front (opened if closed).
    pub show_on_call: bool,
    pub capture: Option<String>,
    pub playback: Option<String>,
    pub sip_port: u16,
    /// Absolute path of a custom ringtone file; None = the embedded default (ring.rs).
    pub ringtone: Option<String>,
    /// Volumes in percent. Call ones (bridge levels, 100 = unchanged, above boosts) up to `MAX_CALL_VOLUME`, ring ones
    /// (100 = file as is) up to `MAX_RING_VOLUME`.
    pub mic_volume: u16,
    pub speaker_volume: u16,
    pub ring_volume: u16,
    /// RNNoise on the microphone of calls.
    pub noise_suppression: bool,
    /// UI language: "system" (Windows locale), "en" or "fr" (i18n::set_language).
    pub language: String,
    /// Each account sees only its own contacts; false shares them all (model::contacts::Scope).
    pub phonebook_per_account: bool,
    /// How the names of contacts are written.
    pub names_start_with: NamePart,
    /// Order of the contact lists.
    pub sort_names_by: NamePart,
}

pub const MAX_CALL_VOLUME: u16 = 200;
pub const MAX_RING_VOLUME: u16 = 100;

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            autostart: false,
            keep_in_tray: true,
            show_on_call: true,
            noise_suppression: true,
            capture: None,
            playback: None,
            sip_port: 0,
            ringtone: None,
            mic_volume: 100,
            speaker_volume: 100,
            ring_volume: 100,
            language: "system".into(),
            phonebook_per_account: true,
            names_start_with: NamePart::First,
            sort_names_by: NamePart::Last,
        }
    }
}

impl Settings {
    /// Brings the volumes into their ranges: they come from the UI.
    pub fn clamp_volumes(&mut self) {
        self.mic_volume = self.mic_volume.min(MAX_CALL_VOLUME);
        self.speaker_volume = self.speaker_volume.min(MAX_CALL_VOLUME);
        self.ring_volume = self.ring_volume.min(MAX_RING_VOLUME);
    }
}

/// Percent to a gain factor (1.0 = unchanged), capped at `max` percent.
pub fn volume_level(percent: u16, max: u16) -> f32 {
    f32::from(percent.min(max)) / 100.0
}

/// A third-party source of contacts, shared by the accounts that tick it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Directory {
    pub id: String,
    pub name: String,
    pub kind: DirectoryKind,
    pub server: String,
    /// None = the Windows session.
    pub username: Option<String>,
    pub folders: Vec<DirectoryFolder>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub enum DirectoryKind {
    #[default]
    Exchange,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DirectoryFolder {
    pub id: String,
    pub path: String,
}

/// The contacts of a directory as its last successful update found them.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DirectoryCopy {
    /// Id of the directory.
    pub id: String,
    pub updated_ms: u64,
    pub contacts: Vec<Contact>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub accounts: Vec<Account>,
    pub settings: Settings,
    pub directories: Vec<Directory>,
    /// The config file exists but could not be read or backed up: `save` refuses to overwrite it.
    #[serde(skip)]
    pub save_blocked: bool,
}

/// Never fails: a missing or blank file gives the default, a corrupt one is moved to `<name>.<millis>.bak` first.
/// The flag is true when the file exists but could not be read or backed up: saving over it would lose data.
fn read_json<T: DeserializeOwned + Default>(path: &Path) -> (T, bool) {
    read_json_with(path, |from, to| fs::rename(from, to))
}

fn read_json_with<T: DeserializeOwned + Default>(path: &Path, backup: impl Fn(&Path, &Path) -> io::Result<()>) -> (T, bool) {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (T::default(), false),
        Err(_) => return (T::default(), true),
    };
    // Editors on Windows like to prepend a BOM, which serde_json rejects.
    let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    if body.iter().all(u8::is_ascii_whitespace) {
        return (T::default(), false);
    }
    match serde_json::from_slice(body) {
        Ok(v) => (v, false),
        Err(_) => (T::default(), backup(path, &backup_path(path)).is_err()),
    }
}

/// Bumped until free so an earlier backup is never overwritten.
fn backup_path(path: &Path) -> PathBuf {
    let mut ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    loop {
        let bak = path.with_file_name(format!("{name}.{ms}.bak"));
        if !bak.exists() {
            return bak;
        }
        ms += 1;
    }
}

/// Atomic: writes and syncs a temp file then renames it over the target.
fn write_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(serde_json::to_string_pretty(value)?.as_bytes())?;
    f.sync_all()?;
    drop(f);
    fs::rename(&tmp, path)
}

pub fn load(dir: &Path) -> Config {
    let (mut cfg, blocked): (Config, bool) = read_json(&dir.join(CONFIG_FILE));
    cfg.save_blocked = blocked;
    cfg.set_default(None);
    cfg
}

impl Config {
    /// Exactly one default among the enabled accounts (none without any): `key` if given and one of them, else the current default, else the first.
    pub fn set_default(&mut self, key: Option<&str>) {
        let find = |f: &dyn Fn(&Account) -> bool| self.accounts.iter().position(|a| a.enabled && f(a));
        let chosen = find(&|a| key == Some(a.key.as_str())).or_else(|| find(&|a| a.is_default)).or_else(|| find(&|_| true));
        for (i, a) in self.accounts.iter_mut().enumerate() {
            a.is_default = Some(i) == chosen;
        }
    }
}

pub fn save(dir: &Path, cfg: &Config) -> io::Result<()> {
    if cfg.save_blocked {
        return Err(io::Error::other("accounts.json could not be read; not overwriting it"));
    }
    write_json(&dir.join(CONFIG_FILE), cfg)
}

pub fn load_history(dir: &Path) -> Vec<HistoryEntry> {
    read_json(&dir.join(HISTORY_FILE)).0
}

pub fn append_history(dir: &Path, entry: &HistoryEntry) -> io::Result<()> {
    edit_history(dir, |h| {
        h.push(entry.clone());
        // At most HISTORY_MAX entries per account: drop that account's oldest.
        let excess = h.iter().filter(|e| e.key == entry.key).count().saturating_sub(HISTORY_MAX);
        let mut seen = 0;
        h.retain(|e| {
            e.key != entry.key || {
                seen += 1;
                seen > excess
            }
        });
    })
}

/// Removes the entry of that call (start time and number identify it).
pub fn remove_history(dir: &Path, at_ms: u64, remote: &str) -> io::Result<()> {
    edit_history(dir, |h| h.retain(|e| !(e.at_ms == at_ms && e.remote == remote)))
}

/// Rewrites the history through `f`; refused when the file exists but could not be read (it would be overwritten).
fn edit_history(dir: &Path, f: impl FnOnce(&mut Vec<HistoryEntry>)) -> io::Result<()> {
    let (mut h, blocked): (Vec<HistoryEntry>, bool) = read_json(&dir.join(HISTORY_FILE));
    if blocked {
        return Err(io::Error::other("history.json could not be read; not overwriting it"));
    }
    f(&mut h);
    write_json(&dir.join(HISTORY_FILE), &h)
}

/// Empties the history of an account; refused like `append_history` when the file exists but could not be read.
pub fn clear_history(dir: &Path, key: &str) -> io::Result<()> {
    edit_history(dir, |h| h.retain(|e| e.key != key))
}

/// The flag is true when the file exists but could not be read: saving over it would lose the contacts.
pub fn load_contacts(dir: &Path) -> (Vec<Contact>, bool) {
    read_json(&dir.join(CONTACTS_FILE))
}

/// Local contacts only: a directory contact never reaches the file.
pub fn save_contacts(dir: &Path, contacts: &[Contact]) -> io::Result<()> {
    let local: Vec<&Contact> = contacts.iter().filter(|c| c.directory.is_empty()).collect();
    write_json(&dir.join(CONTACTS_FILE), &local)
}

/// The copies of the directories still in the config. Only a cache: an unreadable file gives nothing and the next update writes it again, so no backup.
pub fn load_directories(dir: &Path, cfg: &Config) -> Vec<DirectoryCopy> {
    let bytes = fs::read(dir.join(DIRECTORIES_FILE)).unwrap_or_default();
    let mut copies: Vec<DirectoryCopy> = serde_json::from_slice(&bytes).unwrap_or_default();
    copies.retain(|c| cfg.directories.iter().any(|d| d.id == c.id));
    copies
}

pub fn save_directories(dir: &Path, copies: &[DirectoryCopy]) -> io::Result<()> {
    write_json(&dir.join(DIRECTORIES_FILE), &copies)
}

pub trait Secrets: Send + Sync {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&self, key: &str, pw: &str) -> Result<(), String>;
    /// Nothing to delete is a success.
    fn delete(&self, key: &str) -> Result<(), String>;
}

/// Windows Credential Manager, service `Voxophone`, user = account key.
pub struct KeyringSecrets;

impl KeyringSecrets {
    fn entry(key: &str) -> Result<keyring::Entry, keyring::Error> {
        keyring::Entry::new("Voxophone", key)
    }
}

impl Secrets for KeyringSecrets {
    fn get(&self, key: &str) -> Option<String> {
        Self::entry(key).ok()?.get_password().ok()
    }
    fn set(&self, key: &str, pw: &str) -> Result<(), String> {
        Self::entry(key).and_then(|e| e.set_password(pw)).map_err(|e| e.to_string())
    }
    fn delete(&self, key: &str) -> Result<(), String> {
        match Self::entry(key).and_then(|e| e.delete_credential()) {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

/// In-memory store for tests.
#[derive(Default)]
pub struct MemSecrets(std::sync::Mutex<std::collections::HashMap<String, String>>);

impl Secrets for MemSecrets {
    fn get(&self, key: &str) -> Option<String> {
        self.0.lock().unwrap().get(key).cloned()
    }
    fn set(&self, key: &str, pw: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(key.into(), pw.into());
        Ok(())
    }
    fn delete(&self, key: &str) -> Result<(), String> {
        self.0.lock().unwrap().remove(key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn acct(name: &str, default: bool) -> Account {
        Account {
            is_default: default,
            ..Account::new(name, "101")
        }
    }

    #[test]
    fn roundtrip_config() {
        let d = tempfile::tempdir().unwrap();
        let cfg = Config {
            accounts: vec![acct("A", true)],
            settings: Settings {
                autostart: true,
                keep_in_tray: false,
                show_on_call: false,
                capture: Some("mic".into()),
                playback: None,
                sip_port: 5070,
                ringtone: Some("C:\ring.wav".into()),
                mic_volume: 150,
                speaker_volume: 80,
                ring_volume: 60,
                noise_suppression: false,
                language: "en".into(),
                phonebook_per_account: false,
                names_start_with: NamePart::Last,
                sort_names_by: NamePart::First,
            },
            directories: vec![Directory {
                id: "d1".into(),
                name: "Company".into(),
                kind: DirectoryKind::Exchange,
                server: "mail.example.com".into(),
                username: Some("user".into()),
                folders: vec![DirectoryFolder { id: "f1".into(), path: "Public/Phones".into() }],
            }],
            ..Config::default()
        };
        save(d.path(), &cfg).unwrap();
        assert_eq!(load(d.path()), cfg);
    }

    #[test]
    fn older_file_without_directories_loads() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("accounts.json"), r#"{"accounts":[{"key":"k","extension":"101"}],"settings":{}}"#).unwrap();
        let cfg = load(d.path());
        assert_eq!(cfg.accounts.len(), 1);
        assert!(cfg.accounts[0].directories.is_empty() && cfg.directories.is_empty());
    }

    #[test]
    fn directory_contacts_are_not_saved() {
        let d = tempfile::tempdir().unwrap();
        let local = Contact {
            id: "l".into(),
            last_name: "Local".into(),
            ..Default::default()
        };
        let remote = Contact {
            id: "r".into(),
            last_name: "Remote".into(),
            directory: "d1".into(),
            ..Default::default()
        };
        save_contacts(d.path(), &[local.clone(), remote]).unwrap();
        assert_eq!(load_contacts(d.path()), (vec![local], false));
    }

    #[test]
    fn missing_file_is_default() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(load(d.path()), Config::default());
        assert_eq!(Settings::default().sip_port, 0);
    }

    #[test]
    fn corrupt_file_is_backed_up() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("accounts.json"), "{ garbage").unwrap();
        assert_eq!(load(d.path()), Config::default());
        let baks: Vec<_> = fs::read_dir(d.path()).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "bak")).collect();
        assert_eq!(baks.len(), 1);
        assert!(baks[0].file_name().unwrap().to_string_lossy().starts_with("accounts.json."));
        assert_eq!(fs::read_to_string(&baks[0]).unwrap(), "{ garbage");
        assert!(!d.path().join("accounts.json").exists());
        assert!(!load(d.path()).save_blocked);
    }

    #[test]
    fn bom_file_loads() {
        let d = tempfile::tempdir().unwrap();
        let mut data = vec![0xEF, 0xBB, 0xBF];
        data.extend_from_slice(br#"{"accounts":[],"settings":{"autostart":true}}"#);
        fs::write(d.path().join("accounts.json"), data).unwrap();
        assert!(load(d.path()).settings.autostart);
    }

    #[test]
    fn settings_without_ring_fields_load() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("accounts.json"), r#"{"accounts":[],"settings":{"autostart":true,"capture":null,"playback":"Casque","sipPort":5070}}"#).unwrap();
        let s = load(d.path()).settings;
        assert_eq!((s.playback.as_deref(), s.sip_port), (Some("Casque"), 5070));
        assert_eq!(s.ringtone, None);
        assert!(s.keep_in_tray);
        assert!(s.show_on_call);
        assert!(s.noise_suppression);
        assert!(s.phonebook_per_account);
        assert_eq!((s.mic_volume, s.speaker_volume, s.ring_volume), (100, 100, 100));
        assert!(d.path().join("accounts.json").exists(), "not moved to .bak");
    }

    #[test]
    fn settings_with_removed_headset_fields_load() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("accounts.json"), r#"{"accounts":[],"settings":{"ringOnHeadset":true,"headsetRingVolume":30,"ringDevice":"Haut-parleurs","ringVolume":40}}"#).unwrap();
        assert_eq!(load(d.path()).settings.ring_volume, 40);
        assert!(d.path().join("accounts.json").exists(), "not moved to .bak");
    }

    #[test]
    fn volumes_default_and_clamp() {
        let mut s = Settings::default();
        assert_eq!((s.mic_volume, s.speaker_volume, s.ring_volume), (100, 100, 100));
        (s.mic_volume, s.speaker_volume, s.ring_volume) = (500, 150, 101);
        s.clamp_volumes();
        assert_eq!((s.mic_volume, s.speaker_volume, s.ring_volume), (200, 150, 100));
        assert_eq!(volume_level(100, MAX_CALL_VOLUME), 1.0);
        assert_eq!(volume_level(0, MAX_CALL_VOLUME), 0.0);
        assert_eq!(volume_level(150, MAX_CALL_VOLUME), 1.5);
        assert_eq!(volume_level(9999, MAX_CALL_VOLUME), 2.0);
        assert_eq!(volume_level(150, MAX_RING_VOLUME), 1.0);
    }

    #[test]
    fn account_missing_fields_loads() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("accounts.json"), r#"{"accounts":[{"key":"k","displayName":"A","extension":"101","server":"10.0.0.1"}]}"#).unwrap();
        let a = &load(d.path()).accounts[0];
        assert_eq!((a.key.as_str(), a.server.as_str(), a.pickup_prefix.as_str(), a.voicemail_number.as_str()), ("k", "10.0.0.1", "**", "*97"));
        assert!(a.hotkeys.is_empty() && a.auth_user.is_none());
        assert!(d.path().join("accounts.json").exists(), "not moved to .bak");
    }

    #[test]
    fn old_blf_strings_load_as_placed_hotkeys() {
        let d = tempfile::tempdir().unwrap();
        let json = r#"{"accounts":[{"key":"k","blf":["9902","9903| Accueil ",{"extension":"9904","position":9},{"kind":"speedDial","target":"*46","position":2,"inCall":"dtmf"}]}]}"#;
        fs::write(d.path().join("accounts.json"), json).unwrap();
        let hotkeys = &load(d.path()).accounts[0].hotkeys;
        let got: Vec<_> = hotkeys.iter().map(|e| (e.kind, e.target.as_str(), e.name.as_str(), e.position)).collect();
        let blf = HotkeyKind::Blf;
        assert_eq!(got, [(blf, "9902", "", 0), (blf, "9903", "Accueil", 1), (blf, "9904", "", 9), (HotkeyKind::SpeedDial, "*46", "", 2)]);
        assert_eq!(hotkeys[3].in_call, InCall::Dtmf);
        assert!(hotkeys.iter().all(|h| h.show_target));
        assert_eq!(hotkeys[0].in_call, InCall::Nothing);
    }

    #[test]
    fn exactly_one_default_after_load() {
        let d = tempfile::tempdir().unwrap();
        for flags in [[false, false, false], [false, true, true], [true, true, true]] {
            let cfg = Config {
                accounts: flags.iter().map(|&f| acct("x", f)).collect(),
                settings: Settings::default(),
                ..Config::default()
            };
            save(d.path(), &cfg).unwrap();
            let got = load(d.path());
            let defaults: Vec<_> = got.accounts.iter().map(|a| a.is_default).collect();
            let first = flags.iter().position(|&f| f).unwrap_or(0);
            assert_eq!(defaults.iter().filter(|&&f| f).count(), 1);
            assert!(defaults[first]);
        }
    }

    #[test]
    fn history_keeps_last_200_per_account() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..206u64 {
            let e = HistoryEntry {
                // The first entry is another account's: the cap of "k" leaves it alone.
                key: if i == 0 { "other".into() } else { "k".into() },
                remote: "r".into(),
                name: "r".into(),
                incoming: false,
                answered: true,
                at_ms: i,
                duration_s: 1,
                busy: false,
            };
            append_history(d.path(), &e).unwrap();
        }
        let h = load_history(d.path());
        assert_eq!(h.len(), 201);
        assert_eq!((h[0].at_ms, h[1].at_ms, h[200].at_ms), (0, 6, 205));
        let last = h.last().unwrap().clone();
        remove_history(d.path(), last.at_ms, &last.remote).unwrap();
        assert_eq!(load_history(d.path()).len(), 200);
        assert!(!load_history(d.path()).contains(&last));
        clear_history(d.path(), "k").unwrap();
        assert_eq!(load_history(d.path()).len(), 1);
        clear_history(d.path(), "other").unwrap();
        assert!(load_history(d.path()).is_empty());
    }

    #[test]
    fn corrupt_history_is_backed_up() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("history.json"), "nope").unwrap();
        assert!(load_history(d.path()).is_empty());
        assert!(fs::read_dir(d.path()).unwrap().any(|e| e.unwrap().path().extension().is_some_and(|x| x == "bak")));
    }

    #[test]
    fn contacts_roundtrip() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(load_contacts(d.path()), (vec![], false));
        let list = vec![Contact {
            id: "1".into(),
            key: "a".into(),
            last_name: "H\u{e9}l\u{e8}ne".into(),
            company: "ACME".into(),
            internal: "20".into(),
            landline: "0211234567".into(),
            mobile: "+41791112233".into(),
            ..Default::default()
        }];
        save_contacts(d.path(), &list).unwrap();
        assert_eq!(load_contacts(d.path()), (list, false));
    }

    #[test]
    fn corrupt_contacts_are_backed_up() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("contacts.json"), "nope").unwrap();
        assert_eq!(load_contacts(d.path()), (vec![], false));
        let baks: Vec<_> = fs::read_dir(d.path()).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "bak")).collect();
        assert_eq!(baks.len(), 1);
        assert_eq!(fs::read_to_string(&baks[0]).unwrap(), "nope");
    }

    #[test]
    fn unreadable_contacts_block_save() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir(d.path().join("contacts.json")).unwrap();
        assert_eq!(load_contacts(d.path()), (vec![], true));
    }

    #[test]
    fn password_never_in_json() {
        let d = tempfile::tempdir().unwrap();
        let secrets = MemSecrets::default();
        let a = Account::new("A", "101");
        secrets.set(&a.key, "hunter2-secret").unwrap();
        save(
            d.path(),
            &Config {
                accounts: vec![a.clone()],
                settings: Settings::default(),
                ..Config::default()
            },
        )
        .unwrap();
        let text = fs::read_to_string(d.path().join("accounts.json")).unwrap();
        assert!(!text.contains("hunter2-secret") && !text.to_lowercase().contains("password"));
        assert_eq!(secrets.get(&a.key).as_deref(), Some("hunter2-secret"));
        secrets.delete(&a.key).unwrap();
        assert_eq!(secrets.get(&a.key), None);
    }

    #[test]
    fn unreadable_file_blocks_save() {
        let d = tempfile::tempdir().unwrap();
        // A directory at the path: it exists but cannot be read as a file.
        fs::create_dir(d.path().join("accounts.json")).unwrap();
        let cfg = load(d.path());
        assert!(cfg.save_blocked);
        assert!(save(d.path(), &cfg).is_err());
        assert!(d.path().join("accounts.json").is_dir());
    }

    #[test]
    fn failed_backup_blocks_save() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("accounts.json");
        fs::write(&path, "{ garbage").unwrap();
        let (_, blocked): (Config, bool) = read_json_with(&path, |_, _| Err(io::Error::other("locked")));
        assert!(blocked);
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ garbage");
    }

    #[test]
    fn history_append_refuses_when_backup_fails() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir(d.path().join("history.json")).unwrap();
        let e = HistoryEntry {
            key: "k".into(),
            remote: "r".into(),
            name: "r".into(),
            incoming: false,
            answered: true,
            at_ms: 1,
            duration_s: 1,
            busy: false,
        };
        assert!(append_history(d.path(), &e).is_err());
        assert!(d.path().join("history.json").is_dir());
    }
}
