//! Accounts, settings and call history as JSON in the app data dir; passwords only in Windows Credential Manager.
use crate::model::state::HistoryEntry;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const CONFIG_FILE: &str = "accounts.json";
const HISTORY_FILE: &str = "history.json";
const HISTORY_MAX: usize = 200;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub key: String,
    pub display_name: String,
    pub extension: String,
    pub auth_user: Option<String>,
    pub server: String,
    pub pickup_prefix: String,
    pub blf: Vec<String>,
    pub is_default: bool,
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
            blf: Vec::new(),
            is_default: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub autostart: bool,
    pub capture: Option<String>,
    pub playback: Option<String>,
    pub sip_port: u16,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub accounts: Vec<Account>,
    pub settings: Settings,
}

/// Never fails: a missing or blank file gives the default, a corrupt one is moved to `<name>.<millis>.bak` first.
fn read_json<T: DeserializeOwned + Default>(path: &Path) -> T {
    let Ok(bytes) = fs::read(path) else { return T::default() };
    // Editors on Windows like to prepend a BOM, which serde_json rejects.
    let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    if body.iter().all(u8::is_ascii_whitespace) {
        return T::default();
    }
    serde_json::from_slice(body).unwrap_or_else(|_| {
        let _ = fs::rename(path, backup_path(path));
        T::default()
    })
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
    let mut cfg: Config = read_json(&dir.join(CONFIG_FILE));
    // Exactly one default account: the first flagged one, else the first.
    let first = cfg.accounts.iter().position(|a| a.is_default).unwrap_or(0);
    for (i, a) in cfg.accounts.iter_mut().enumerate() {
        a.is_default = i == first;
    }
    cfg
}

pub fn save(dir: &Path, cfg: &Config) -> io::Result<()> {
    write_json(&dir.join(CONFIG_FILE), cfg)
}

pub fn load_history(dir: &Path) -> Vec<HistoryEntry> {
    read_json(&dir.join(HISTORY_FILE))
}

pub fn append_history(dir: &Path, entry: &HistoryEntry) -> io::Result<()> {
    let mut h = load_history(dir);
    h.push(entry.clone());
    h.drain(..h.len().saturating_sub(HISTORY_MAX));
    write_json(&dir.join(HISTORY_FILE), &h)
}

pub trait Secrets: Send + Sync {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&self, key: &str, pw: &str) -> Result<(), String>;
    fn delete(&self, key: &str);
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
    fn delete(&self, key: &str) {
        if let Ok(e) = Self::entry(key) {
            let _ = e.delete_credential();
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
    fn delete(&self, key: &str) {
        self.0.lock().unwrap().remove(key);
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
                capture: Some("mic".into()),
                playback: None,
                sip_port: 5070,
            },
        };
        save(d.path(), &cfg).unwrap();
        assert_eq!(load(d.path()), cfg);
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
    fn exactly_one_default_after_load() {
        let d = tempfile::tempdir().unwrap();
        for flags in [[false, false, false], [false, true, true], [true, true, true]] {
            let cfg = Config {
                accounts: flags.iter().map(|&f| acct("x", f)).collect(),
                settings: Settings::default(),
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
    fn history_keeps_last_200() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..205u64 {
            let e = HistoryEntry {
                key: "k".into(),
                remote: "r".into(),
                incoming: false,
                answered: true,
                at_ms: i,
                duration_s: 1,
            };
            append_history(d.path(), &e).unwrap();
        }
        let h = load_history(d.path());
        assert_eq!(h.len(), 200);
        assert_eq!((h[0].at_ms, h[199].at_ms), (5, 204));
    }

    #[test]
    fn corrupt_history_is_backed_up() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("history.json"), "nope").unwrap();
        assert!(load_history(d.path()).is_empty());
        assert!(fs::read_dir(d.path()).unwrap().any(|e| e.unwrap().path().extension().is_some_and(|x| x == "bak")));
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
            },
        )
        .unwrap();
        let text = fs::read_to_string(d.path().join("accounts.json")).unwrap();
        assert!(!text.contains("hunter2-secret") && !text.to_lowercase().contains("password"));
        assert_eq!(secrets.get(&a.key).as_deref(), Some("hunter2-secret"));
        secrets.delete(&a.key);
        assert_eq!(secrets.get(&a.key), None);
    }
}
