//! Contacts of third-party directories: Exchange public folders, read only. One thread updates them, at start, every hour and on demand.
pub mod ews;
pub mod winhttp;

use crate::app::{now_ms, App};
use crate::i18n::t;
use crate::model::contacts::Contact;
use crate::model::state::DirectoryView;
use crate::store::{self, Directory, DirectoryCopy};
use ews::{EwsError, Server, Transport};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use winhttp::HttpError;

const PERIOD: Duration = Duration::from_secs(60 * 60);

/// Its lock also keeps a directory's settings and its password together: both are changed, or read to sign in, while it is held,
/// so a password never goes to another server than its own. Never held during a fetch.
#[derive(Default)]
pub struct Updates {
    /// Per directory, raised when it is deleted or saved with anything but a new name: a result fetched before that is dropped.
    generations: HashMap<String, u64>,
    /// Ids to update as soon as possible.
    wanted: BTreeSet<String>,
    /// Ids whose sign-in was refused: left alone by the hourly update, as repeated refusals lock the Windows account.
    refused: HashSet<String>,
}

impl Updates {
    fn generation(&self, id: &str) -> u64 {
        self.generations.get(id).copied().unwrap_or(0)
    }

    fn drop_running(&mut self, id: &str) {
        *self.generations.entry(id.into()).or_default() += 1;
    }
}

/// An update, as decided at its start. No Debug: `server` holds the password.
struct Job {
    directory: Directory,
    /// None = its password is missing.
    server: Option<Server>,
    generation: u64,
}

/// Credential Manager user of the directory's password.
fn secret_key(id: &str) -> String {
    format!("directory:{id}")
}

/// Trims the server and the user name, or says why they are refused.
fn check_server(d: &mut Directory) -> Result<(), String> {
    d.server = d.server.trim().into();
    d.username = d.username.take().map(|u| u.trim().into());
    if !winhttp::valid_host(&d.server) {
        return Err(t("directories.errors.host"));
    }
    if d.username.as_deref() == Some("") {
        return Err(t("directories.errors.username"));
    }
    Ok(())
}

/// The contacts of all the folders, ready to show. Stops at the first error: after a refused sign-in, each new request could count as one more.
fn fetch(transport: &dyn Transport, directory: &Directory) -> Result<Vec<Contact>, EwsError> {
    let mut found = Vec::new();
    for folder in &directory.folders {
        found.extend(ews::contacts(transport, &folder.id)?);
    }
    for (i, c) in found.iter_mut().enumerate() {
        c.id = format!("{}:{i}", directory.id);
        c.directory = directory.id.clone();
    }
    Ok(found)
}

/// The `directories` thread.
pub fn run(handle: AppHandle, woken: Receiver<()>) {
    let app = handle.state::<App>();
    loop {
        app.want_all();
        let next = Instant::now() + PERIOD;
        loop {
            while let Some(job) = app.begin_update() {
                app.emit_state(&handle);
                let result = match &job.server {
                    Some(server) => fetch(server, &job.directory),
                    None => Err(EwsError::Http(HttpError::Auth)),
                };
                if app.finish_update(&job, result) {
                    emit_contacts(&handle);
                }
                app.emit_state(&handle);
            }
            match woken.recv_timeout(next.saturating_duration_since(Instant::now())) {
                Ok(()) => {}
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

/// The windows read the contacts again.
pub fn emit_contacts(handle: &AppHandle) {
    if let Err(e) = handle.emit("contacts", ()) {
        eprintln!("directories: emit contacts failed: {e}");
    }
}

impl App {
    /// Rebuilds the views from the config and the copies. Under the `updates` lock, once the thread runs.
    pub fn sync_directories(&self) {
        let ids: Vec<String> = self.cfg.lock().unwrap().directories.iter().map(|d| d.id.clone()).collect();
        let copies: HashMap<String, (u64, u32)> = self.copies.lock().unwrap().iter().map(|c| (c.id.clone(), (c.updated_ms, c.contacts.len() as u32))).collect();
        let mut state = self.state.lock().unwrap();
        let old = std::mem::take(&mut state.directories);
        state.directories = ids
            .into_iter()
            .map(|id| {
                let copy = copies.get(&id);
                let running = old.iter().find(|v| v.id == id);
                DirectoryView {
                    updating: running.is_some_and(|v| v.updating),
                    updated_ms: copy.map(|c| c.0),
                    count: copy.map_or(0, |c| c.1),
                    error: running.and_then(|v| v.error.clone()),
                    id,
                }
            })
            .collect();
    }

    /// The user name and password to sign in with; None = the Windows session.
    /// Without a typed password, the stored one, only for the server and the user name it was saved with. Under the `updates` lock.
    fn directory_login(&self, d: &Directory, password: Option<&str>) -> Result<Option<(String, String)>, String> {
        let Some(username) = &d.username else { return Ok(None) };
        let stored = || {
            let same = self.cfg.lock().unwrap().directories.iter().any(|o| o.id == d.id && o.server == d.server && o.username == d.username);
            same.then(|| self.secrets.get(&secret_key(&d.id))).flatten()
        };
        let password = password.filter(|p| !p.is_empty()).map(String::from).or_else(stored);
        password.map(|p| Some((username.clone(), p))).ok_or_else(|| t("directories.errors.password"))
    }

    /// What `directory_folders` signs in to: the settings of a form, not saved yet.
    pub fn directory_server(&self, mut d: Directory, password: Option<String>) -> Result<Server, String> {
        check_server(&mut d)?;
        let _updates = self.updates.lock().unwrap();
        let login = self.directory_login(&d, password.as_deref())?;
        Ok(Server { host: d.server, login })
    }

    /// Adds the directory (blank or unknown id) or replaces it: on an error nothing changed. `password` None or blank keeps the stored one.
    /// Anything but a new name starts an update.
    pub fn save_directory(&self, mut d: Directory, password: Option<String>) -> Result<(), String> {
        d.name = d.name.trim().into();
        if d.name.is_empty() {
            return Err(t("directories.errors.name"));
        }
        check_server(&mut d)?;
        if d.folders.is_empty() {
            return Err(t("directories.errors.noFolder"));
        }
        if d.id.trim().is_empty() {
            d.id = uuid::Uuid::new_v4().to_string();
        }
        let typed = password.filter(|p| !p.is_empty() && d.username.is_some());
        let mut updates = self.updates.lock().unwrap();
        self.directory_login(&d, typed.as_deref())?;
        let key = secret_key(&d.id);
        let previous = self.secrets.get(&key);
        if let Some(password) = &typed {
            self.secrets.set(&key, password).map_err(|e| {
                eprintln!("secrets: {e}");
                t("errors.savePassword")
            })?;
        }
        let saved = self.update_config(|cfg| {
            Ok(match cfg.directories.iter_mut().find(|o| o.id == d.id) {
                Some(slot) => Some(std::mem::replace(slot, d.clone())),
                None => {
                    cfg.directories.push(d.clone());
                    None
                }
            })
        });
        if saved.is_err() && typed.is_some() && !previous.is_some_and(|old| self.secrets.set(&key, &old).is_ok()) {
            // Better none than one for settings that were not saved.
            self.secrets.delete(&key);
        }
        let old = saved?;
        if d.username.is_none() {
            self.secrets.delete(&key);
        }
        updates.refused.remove(&d.id);
        let same = old.is_some_and(|old| Directory { name: d.name.clone(), ..old } == d);
        if typed.is_some() || !same {
            updates.drop_running(&d.id);
            updates.wanted.insert(d.id);
            let _ = self.wake.send(());
        }
        self.sync_directories();
        Ok(())
    }

    /// With its ticks, its password and its contacts.
    pub fn delete_directory(&self, id: &str) -> Result<(), String> {
        let mut updates = self.updates.lock().unwrap();
        self.update_config(|cfg| {
            cfg.directories.retain(|d| d.id != id);
            for a in &mut cfg.accounts {
                a.directories.retain(|d| d != id);
            }
            Ok(())
        })?;
        self.secrets.delete(&secret_key(id));
        updates.drop_running(id);
        updates.refused.remove(id);
        self.change_copies(|copies| copies.retain(|c| c.id != id));
        self.sync_directories();
        Ok(())
    }

    /// Asks for an update, even when the sign-in was refused; nothing to do while one runs.
    pub fn update_directory(&self, id: &str) {
        let mut updates = self.updates.lock().unwrap();
        let running = self.state.lock().unwrap().directories.iter().any(|v| v.id == id && v.updating);
        if !running {
            updates.wanted.insert(id.into());
            let _ = self.wake.send(());
        }
    }

    /// Asks for an update of every directory, except those whose sign-in was refused.
    fn want_all(&self) {
        let mut updates = self.updates.lock().unwrap();
        let ids: Vec<String> = self.cfg.lock().unwrap().directories.iter().map(|d| d.id.clone()).filter(|id| !updates.refused.contains(id)).collect();
        updates.wanted.extend(ids);
    }

    /// Takes the next wanted update, with the settings and the password of now.
    fn begin_update(&self) -> Option<Job> {
        let mut updates = self.updates.lock().unwrap();
        let directory = loop {
            let id = updates.wanted.pop_first()?;
            let found = self.cfg.lock().unwrap().directories.iter().find(|d| d.id == id).cloned();
            if let Some(directory) = found {
                break directory;
            }
        };
        let server = self.directory_login(&directory, None).ok().map(|login| Server { host: directory.server.clone(), login });
        self.set_view(&directory.id, |v| v.updating = true);
        Some(Job {
            server,
            generation: updates.generation(&directory.id),
            directory,
        })
    }

    /// Keeps the result of an update, unless the directory was deleted or changed meanwhile. True when its contacts changed.
    fn finish_update(&self, job: &Job, result: Result<Vec<Contact>, EwsError>) -> bool {
        let id = &job.directory.id;
        let mut updates = self.updates.lock().unwrap();
        if updates.generation(id) != job.generation {
            self.set_view(id, |v| v.updating = false);
            return false;
        }
        // Without a password nothing was sent.
        let refused = job.server.is_some() && result == Err(EwsError::Http(HttpError::Auth));
        let (changed, error) = match result {
            Ok(contacts) => {
                let new = DirectoryCopy { id: id.clone(), updated_ms: now_ms(), contacts };
                let changed = self.change_copies(|copies| match copies.iter_mut().find(|c| c.id == *id) {
                    Some(slot) => {
                        let changed = slot.contacts != new.contacts;
                        *slot = new;
                        changed
                    }
                    None => {
                        copies.push(new);
                        true
                    }
                });
                (changed, None)
            }
            Err(e) => {
                eprintln!("directories: update of {id} failed: {}", e.text());
                (false, Some(e.text()))
            }
        };
        if refused {
            updates.refused.insert(id.clone());
        } else {
            updates.refused.remove(id);
        }
        self.sync_directories();
        self.set_view(id, |v| (v.updating, v.error) = (false, error));
        changed
    }

    /// Under the `updates` lock, so the writes follow one another; `copies` itself is free during the write.
    fn change_copies<T>(&self, f: impl FnOnce(&mut Vec<DirectoryCopy>) -> T) -> T {
        let (out, copies) = {
            let mut copies = self.copies.lock().unwrap();
            (f(&mut copies), copies.clone())
        };
        // Only a cache: what is in memory stays good.
        if let Err(e) = store::save_directories(&self.dir, &copies) {
            eprintln!("store: save directories failed: {e}");
        }
        out
    }

    fn set_view(&self, id: &str, f: impl FnOnce(&mut DirectoryView)) {
        if let Some(view) = self.state.lock().unwrap().directories.iter_mut().find(|v| v.id == id) {
            f(view);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ews::tests::{item, page, refused, Fake};
    use super::*;
    use crate::app::tests::{app, cfg, contact};
    use crate::model::state::HistoryEntry;
    use crate::store::{Config, DirectoryFolder};

    fn directory(id: &str) -> Directory {
        Directory {
            id: id.into(),
            name: "Company".into(),
            server: "mail.example.com".into(),
            folders: vec![DirectoryFolder { id: "f1".into(), path: "Phones".into() }],
            ..Directory::default()
        }
    }

    fn with_user(id: &str, username: &str) -> Directory {
        Directory {
            username: Some(username.into()),
            ..directory(id)
        }
    }

    /// Two accounts, `a` having ticked the directory `d` and `b` nothing.
    fn config(d: Directory) -> Config {
        let mut c = cfg();
        c.accounts[0].directories = vec![d.id.clone(), "other".into()];
        c.directories = vec![d];
        c
    }

    /// A folder page with one contact per (name, number).
    fn answer(contacts: &[(&str, &str)]) -> Result<String, HttpError> {
        let items: String = contacts.iter().map(|(name, number)| item("Contact", &[("DisplayName", name)], &[("BusinessPhone", number)])).collect();
        Ok(page(1, true, &items))
    }

    fn view(app: &App, id: &str) -> DirectoryView {
        app.state.lock().unwrap().directories.iter().find(|v| v.id == id).cloned().unwrap()
    }

    /// Runs the next wanted update on canned answers.
    fn update(app: &App, answers: Vec<Result<String, HttpError>>) -> bool {
        let job = app.begin_update().unwrap();
        assert!(view(app, &job.directory.id).updating);
        let changed = app.finish_update(&job, fetch(&Fake::new(answers), &job.directory));
        assert!(!view(app, &job.directory.id).updating);
        changed
    }

    fn names(app: &App) -> Vec<String> {
        app.all_contacts().into_iter().map(|c| c.name).collect()
    }

    fn wanted(app: &App) -> Vec<String> {
        app.updates.lock().unwrap().wanted.iter().cloned().collect()
    }

    #[test]
    fn failed_update_keeps_the_copy() {
        let mut d = directory("d");
        d.folders.push(DirectoryFolder { id: "f2".into(), path: "More".into() });
        let (app, _dir) = app(config(d));
        app.sync_directories();
        app.want_all();
        assert!(update(&app, vec![answer(&[("Alice", "021 123 45 67")]), answer(&[("Bob", "21")])]));
        let first = view(&app, "d");
        assert_eq!((first.count, first.error.clone()), (2, None));
        assert!(first.updated_ms.is_some());
        let ids: Vec<_> = app.all_contacts().into_iter().map(|c| (c.id, c.key, c.directory)).collect();
        assert_eq!(ids, [("d:0".into(), String::new(), "d".into()), ("d:1".into(), String::new(), "d".to_string())]);

        app.update_directory("d");
        assert!(!update(&app, vec![answer(&[("Carl", "22")]), Ok(refused("ErrorFolderNotFound"))]));
        assert_eq!(
            view(&app, "d"),
            DirectoryView {
                error: Some(t("directories.errors.folder")),
                ..first
            }
        );
        assert_eq!(names(&app), ["Alice", "Bob"]);

        app.update_directory("d");
        assert!(update(&app, vec![answer(&[("Carl", "22")]), answer(&[])]));
        assert_eq!((view(&app, "d").count, view(&app, "d").error), (1, None));
        assert_eq!(names(&app), ["Carl"]);
        app.update_directory("d");
        assert!(!update(&app, vec![answer(&[("Carl", "22")]), answer(&[])]), "same contacts");
    }

    #[test]
    fn refused_sign_in_is_not_repeated() {
        let mut d = with_user("d", "user");
        d.folders.push(DirectoryFolder { id: "f2".into(), path: "More".into() });
        let fake = Fake::new(vec![Err(HttpError::Auth), Err(HttpError::Auth)]);
        assert_eq!(fetch(&fake, &d), Err(EwsError::Http(HttpError::Auth)));
        assert_eq!(fake.requests(), 1, "no other folder is tried");

        let (app, _dir) = app(config(d.clone()));
        app.secrets.set("directory:d", "wrong").unwrap();
        app.sync_directories();
        let refuse = || {
            update(&app, vec![Err(HttpError::Auth)]);
            assert!(view(&app, "d").error.is_some());
            app.want_all();
            assert!(wanted(&app).is_empty());
        };
        app.want_all();
        refuse();
        // By hand, however often it was asked for: one try.
        app.update_directory("d");
        app.update_directory("d");
        refuse();
        // Saved again, even with nothing new.
        app.save_directory(d, None).unwrap();
        assert!(wanted(&app).is_empty());
        app.want_all();
        refuse();
        // Another failure says nothing about the sign-in.
        app.update_directory("d");
        update(&app, vec![Err(HttpError::Unreachable)]);
        app.want_all();
        assert_eq!(wanted(&app), ["d"]);
    }

    #[test]
    fn missing_password_never_becomes_the_windows_session() {
        let (app, _dir) = app(config(with_user("d", "user")));
        app.want_all();
        assert!(app.begin_update().unwrap().server.is_none());
    }

    #[test]
    fn no_second_update_while_one_runs() {
        let (app, _dir) = app(config(directory("d")));
        app.sync_directories();
        app.want_all();
        let _job = app.begin_update().unwrap();
        app.update_directory("d");
        app.update_directory("unknown");
        assert!(app.begin_update().is_none());
        // Saved meanwhile: the running one no longer counts.
        app.save_directory(
            Directory {
                server: "other.example.com".into(),
                ..directory("d")
            },
            None,
        )
        .unwrap();
        assert_eq!(app.begin_update().unwrap().server.unwrap().host, "other.example.com");
    }

    #[test]
    fn late_result_is_dropped() {
        let start = with_user("d", "user");
        let folders = vec![DirectoryFolder { id: "f2".into(), path: "More".into() }];
        let pw = || Some("new".to_string());
        type Change = Box<dyn Fn(&App)>;
        let save = |d: Directory, password: Option<String>| -> Change { Box::new(move |app| app.save_directory(d.clone(), password.clone()).unwrap()) };
        let changes: Vec<Change> = vec![
            Box::new(|app| app.delete_directory("d").unwrap()),
            save(
                Directory {
                    server: "other.example.com".into(),
                    ..start.clone()
                },
                pw(),
            ),
            save(with_user("d", "else"), pw()),
            save(directory("d"), None),
            save(Directory { folders, ..start.clone() }, None),
            save(start.clone(), pw()),
        ];
        for (i, change) in changes.iter().enumerate() {
            for late in [answer(&[("Late", "21")]), Err(HttpError::Auth)] {
                let (app, _dir) = app(config(start.clone()));
                app.secrets.set("directory:d", "old").unwrap();
                app.sync_directories();
                app.want_all();
                let job = app.begin_update().unwrap();
                change(&app);
                assert!(!app.finish_update(&job, fetch(&Fake::new(vec![late]), &job.directory)), "{i}");
                assert!(app.all_contacts().is_empty() && store::load_directories(&app.dir, &config(start.clone())).is_empty(), "{i}");
                assert!(app.updates.lock().unwrap().refused.is_empty(), "{i}");
                let state = app.state.lock().unwrap().directories.clone();
                assert!(state.iter().all(|v| !v.updating && v.error.is_none() && v.updated_ms.is_none()), "{i}");
                assert_eq!(state.len(), usize::from(i > 0));
            }
        }
        // A new name or a tick is no reason to drop it.
        let (app, _dir) = app(config(start.clone()));
        app.secrets.set("directory:d", "old").unwrap();
        app.sync_directories();
        app.want_all();
        let job = app.begin_update().unwrap();
        app.save_directory(Directory { name: "Renamed".into(), ..start }, None).unwrap();
        assert!(wanted(&app).is_empty(), "nothing to fetch");
        assert!(app.finish_update(&job, fetch(&Fake::new(vec![answer(&[("Alice", "21")])]), &job.directory)));
        assert_eq!(app.cfg.lock().unwrap().directories[0].name, "Renamed");
    }

    #[test]
    fn copy_survives_a_restart() {
        let (app, _dir) = app(config(directory("d")));
        app.sync_directories();
        app.want_all();
        update(&app, vec![answer(&[("Alice", "21")])]);
        let cfg = app.cfg.lock().unwrap().clone();
        let loaded = store::load_directories(&app.dir, &cfg);
        assert_eq!(loaded, *app.copies.lock().unwrap());
        assert_eq!(loaded[0].contacts[0].name, "Alice");
        let before = view(&app, "d");
        app.state.lock().unwrap().directories.clear();
        app.sync_directories();
        assert_eq!(view(&app, "d"), before);
        assert!(store::load_directories(&app.dir, &crate::app::tests::cfg()).is_empty(), "directory no longer in the config");
        std::fs::write(app.dir.join("directories.json"), "[{\"id\":").unwrap();
        assert!(store::load_directories(&app.dir, &cfg).is_empty());
        app.update_directory("d");
        update(&app, vec![answer(&[("Alice", "21")])]);
        assert_eq!(store::load_directories(&app.dir, &cfg).len(), 1);
    }

    #[test]
    fn save_directory_is_checked() {
        let (app, _dir) = app(cfg());
        let refused = |d: Directory, password: Option<&str>| app.save_directory(d, password.map(String::from)).unwrap_err();
        assert_eq!(refused(Directory { name: " ".into(), ..directory("") }, None), t("directories.errors.name"));
        for server in ["", "https://mail.example.com", "mail.example.com:443", "mail.example.com/EWS"] {
            assert_eq!(refused(Directory { server: server.into(), ..directory("") }, None), t("directories.errors.host"), "{server}");
        }
        assert_eq!(refused(Directory { folders: vec![], ..directory("") }, None), t("directories.errors.noFolder"));
        assert_eq!(refused(with_user("", " "), Some("pw")), t("directories.errors.username"));
        for password in [None, Some("")] {
            assert_eq!(refused(with_user("", "user"), password), t("directories.errors.password"));
        }
        assert!(app.cfg.lock().unwrap().directories.is_empty() && !app.dir.join("accounts.json").exists());

        let typed = Directory {
            server: " mail.example.com ".into(),
            ..with_user("", " user ")
        };
        app.save_directory(typed, Some("hunter2-secret".into())).unwrap();
        let saved = app.cfg.lock().unwrap().directories[0].clone();
        assert!(!saved.id.is_empty());
        assert_eq!((saved.server.as_str(), saved.username.as_deref()), ("mail.example.com", Some("user")));
        assert_eq!(store::load(&app.dir).directories, std::slice::from_ref(&saved));
        assert_eq!(app.secrets.get(&secret_key(&saved.id)).as_deref(), Some("hunter2-secret"));
        assert!(!std::fs::read_to_string(app.dir.join("accounts.json")).unwrap().contains("hunter2-secret"));
        assert_eq!(wanted(&app), std::slice::from_ref(&saved.id));
        assert_eq!(view(&app, &saved.id).count, 0);
        // Back to the Windows session: the password is of no use any more.
        app.save_directory(Directory { username: None, ..saved.clone() }, None).unwrap();
        assert_eq!(app.secrets.get(&secret_key(&saved.id)), None);
    }

    #[test]
    fn unsaved_directory_changes_no_password() {
        let (app, _dir) = app(Config {
            save_blocked: true,
            ..config(with_user("d", "user"))
        });
        app.secrets.set("directory:d", "old").unwrap();
        for id in ["d", "new"] {
            assert_eq!(app.save_directory(with_user(id, "else"), Some("new".into())), Err(t("errors.saveConfig")));
        }
        assert_eq!(app.secrets.get("directory:d").as_deref(), Some("old"));
        assert_eq!(app.secrets.get("directory:new"), None);
        assert!(app.delete_directory("d").is_err());
        assert_eq!(app.secrets.get("directory:d").as_deref(), Some("old"));
        assert!(wanted(&app).is_empty());
    }

    #[test]
    fn stored_password_is_not_sent_elsewhere() {
        let (app, _dir) = app(config(with_user("d", "user")));
        app.secrets.set("directory:d", "old").unwrap();
        let login = |d: Directory, password: Option<&str>| app.directory_server(d, password.map(String::from)).map(|s| s.login);
        let used = |password: &str| Ok(Some(("user".to_string(), password.to_string())));
        assert_eq!(login(with_user("d", " user"), None), used("old"));
        assert_eq!(login(with_user("d", "user"), Some("")), used("old"));
        assert_eq!(login(with_user("d", "user"), Some("typed")), used("typed"));
        assert_eq!(login(directory("d"), None), Ok(None));
        let moved = Directory {
            server: "other.example.com".into(),
            ..with_user("d", "user")
        };
        for d in [moved.clone(), with_user("d", "else"), with_user("", "user"), with_user("unknown", "user")] {
            assert_eq!(login(d.clone(), None), Err(t("directories.errors.password")));
            assert_eq!(app.save_directory(d, None), Err(t("directories.errors.password")));
        }
        assert_eq!(login(moved, Some("typed")), used("typed"));
        assert_eq!(login(Directory { server: "https://x".into(), ..directory("") }, None), Err(t("directories.errors.host")));
    }

    #[test]
    fn delete_directory_cleans_up() {
        let mut c = config(with_user("d", "user"));
        c.directories.push(directory("other"));
        c.accounts[1].directories = vec!["d".into()];
        let (app, _dir) = app(c);
        app.secrets.set("directory:d", "old").unwrap();
        app.sync_directories();
        app.want_all();
        update(&app, vec![answer(&[("Alice", "21")])]);
        update(&app, vec![answer(&[("Bob", "22")])]);
        app.update_directory("d");
        app.delete_directory("d").unwrap();
        let cfg = store::load(&app.dir);
        assert_eq!(cfg, *app.cfg.lock().unwrap());
        assert_eq!(cfg.directories, [directory("other")]);
        assert_eq!((cfg.accounts[0].directories.as_slice(), cfg.accounts[1].directories.len()), (["other".to_string()].as_slice(), 0));
        assert_eq!(app.secrets.get("directory:d"), None);
        assert_eq!(names(&app), ["Bob"]);
        assert!(!std::fs::read_to_string(app.dir.join("directories.json")).unwrap().contains("Alice"));
        assert_eq!(app.state.lock().unwrap().directories.iter().map(|v| v.id.clone()).collect::<Vec<_>>(), ["other"]);
        assert!(app.begin_update().is_none());
    }

    #[test]
    fn names_come_from_directories() {
        let (app, _dir) = app(config(directory("d")));
        app.contacts.lock().unwrap().list = vec![contact("1", "a", "Local", "21")];
        app.sync_directories();
        app.want_all();
        update(&app, vec![answer(&[("Remote", "21"), ("Alice", "22")])]);
        let (mut cfg, contacts) = (app.cfg.lock().unwrap().clone(), app.all_contacts());
        let name = |cfg: &Config, key: &str, number: &str| {
            let mut history = vec![HistoryEntry {
                key: key.into(),
                remote: number.into(),
                name: "saved".into(),
                incoming: true,
                answered: true,
                at_ms: 0,
                duration_s: 0,
                busy: false,
            }];
            crate::app::name_history(cfg, &contacts, &mut history);
            let name = crate::app::call_name(cfg, &contacts, key, number);
            assert_eq!(history[0].name, name.clone().unwrap_or("saved".into()));
            name
        };
        assert_eq!(name(&cfg, "a", "21").as_deref(), Some("Local"));
        assert_eq!(name(&cfg, "a", "22").as_deref(), Some("Alice"));
        assert_eq!(name(&cfg, "b", "22"), None, "not ticked");
        cfg.settings.phonebook_per_account = false;
        assert_eq!(name(&cfg, "b", "22").as_deref(), Some("Alice"));
    }

    #[test]
    fn directory_contacts_are_read_only() {
        let (app, _dir) = app(config(directory("d")));
        app.sync_directories();
        app.want_all();
        update(&app, vec![answer(&[("Alice", "21")])]);
        let names = |list: Vec<Contact>| list.into_iter().map(|c| c.name).collect::<Vec<_>>();
        assert_eq!(names(app.save_contact(contact("", "a", "Local", "30")).unwrap()), ["Local", "Alice"]);
        assert_eq!(names(app.save_contact(contact("d:0", "a", "Edited", "31")).unwrap()), ["Local", "Alice"]);
        // Gone since the window read its list: not turned into a local contact either.
        assert_eq!(names(app.save_contact(contact("d:9", "a", "Edited", "31")).unwrap()), ["Local", "Alice"]);
        assert_eq!(names(app.delete_contact("d:0").unwrap()), ["Local", "Alice"]);
        let file = app.dir.join("in.csv");
        std::fs::write(&file, "Nom;Mobile\nAlice;0791234567\n").unwrap();
        let imported = app.import_contacts("a", file.to_str().unwrap()).unwrap();
        assert_eq!((imported.added, imported.updated), (1, 0));
        assert_eq!(names(imported.contacts), ["Local", "Alice", "Alice"]);
        assert_eq!(names(store::load_contacts(&app.dir).0), ["Local", "Alice"]);
        assert_eq!(app.copies.lock().unwrap()[0].contacts[0].internal, "21");
        app.delete_account("b").unwrap();
        assert_eq!(app.copies.lock().unwrap().len(), 1);
    }
}
