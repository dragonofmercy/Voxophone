//! Contacts of third-party directories: Exchange public folders, read only. One thread updates them, at start, every hour and on demand.
pub mod ews;
pub mod winhttp;

use crate::app::{now_ms, secret_error, App};
use crate::i18n::{t, t_args};
use crate::model::contacts::Contact;
use crate::model::state::DirectoryView;
use crate::store::{self, Directory, DirectoryCopy};
use ews::{EwsError, Server, Transport};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use winhttp::HttpError;

const PERIOD: Duration = Duration::from_secs(60 * 60);
/// Before the second try of an automatic update that found the server unreachable: the network may not be up yet (start, resume from sleep).
const RETRY: Duration = Duration::from_secs(60);

/// Its lock also keeps a directory's settings and its password together: both are changed, or read to sign in, while it is held,
/// so a password never goes to another server than its own. Never held during a fetch.
#[derive(Default)]
pub struct Updates {
    /// Ids to update as soon as possible; true = automatic, nobody asked for it by hand: it gets a second try when the server is unreachable.
    wanted: BTreeMap<String, bool>,
    /// Id of the one being updated (one at a time, by the `directories` thread); it can be wanted again at the same time.
    /// Cleared when that directory is deleted or saved with anything but a new name: the result is then dropped.
    running: Option<String>,
    /// Why the last update of a directory failed, for the user.
    errors: HashMap<String, String>,
    /// When to try an unreachable server again.
    retries: HashMap<String, Instant>,
    /// Ids whose sign-in was refused, or whose password is missing: the automatic updates leave them alone, as repeated refusals lock the Windows account.
    /// Until a sign-in succeeds, or new settings or a new password are saved.
    refused: HashSet<String>,
}

impl Updates {
    /// The directory was deleted or changed: forgets what was found out about it.
    fn forget(&mut self, id: &str) {
        self.running.take_if(|running| running == id);
        self.refused.remove(id);
        self.errors.remove(id);
    }

    /// An update wanted for another reason than `want_all`; it stays automatic if it was.
    fn want(&mut self, id: String) {
        self.wanted.entry(id).or_insert(false);
    }
}

/// An update, as decided at its start. No Debug: `server` holds the password.
struct Job {
    directory: Directory,
    /// None = its password is missing.
    server: Option<Server>,
    automatic: bool,
}

/// Why an update failed.
#[derive(Debug)]
enum Failure {
    NoPassword,
    /// The path of the folder being read, and the error.
    Folder(String, EwsError),
}

impl Failure {
    /// For the user.
    fn text(&self) -> String {
        match self {
            Failure::Folder(path, EwsError::Server(_) | EwsError::Invalid | EwsError::Http(HttpError::TooLarge)) => t_args("directories.errors.inFolder", &[("folder", path), ("error", &self.cause())]),
            // The connection or the sign-in: any folder would fail the same way.
            _ => self.cause(),
        }
    }

    /// Without the folder: for the log, which holds no name.
    fn cause(&self) -> String {
        match self {
            Failure::NoPassword => t("registration.missingPassword"),
            Failure::Folder(_, e) => e.text(),
        }
    }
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
fn fetch(transport: &dyn Transport, directory: &Directory) -> Result<Vec<Contact>, Failure> {
    let mut found = Vec::new();
    for folder in &directory.folders {
        found.extend(ews::contacts(transport, &folder.id).map_err(|e| Failure::Folder(folder.path.clone(), e))?);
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
    let mut next = Instant::now();
    loop {
        let now = Instant::now();
        if now >= next {
            app.want_all();
            next = now + PERIOD;
        }
        app.want_retries(now);
        while let Some(job) = app.begin_update() {
            app.emit_state(&handle);
            let result = match &job.server {
                Some(server) => fetch(server, &job.directory),
                None => Err(Failure::NoPassword),
            };
            if app.finish_update(&job, result) {
                emit_contacts(&handle);
            }
            app.emit_state(&handle);
        }
        let until = app.next_retry().map_or(next, |at| at.min(next));
        if woken.recv_timeout(until.saturating_duration_since(Instant::now())) == Err(RecvTimeoutError::Disconnected) {
            return;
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
    /// Shows the directories of the config.
    pub fn sync_directories(&self) {
        self.sync_views(&self.updates.lock().unwrap());
    }

    /// Rebuilds the views from the config, the copies and the updates.
    fn sync_views(&self, updates: &Updates) {
        let ids: Vec<String> = self.cfg.lock().unwrap().directories.iter().map(|d| d.id.clone()).collect();
        let copies: HashMap<String, (u64, u32)> = self.copies.lock().unwrap().iter().map(|c| (c.id.clone(), (c.updated_ms, c.contacts.len() as u32))).collect();
        let mut state = self.state.lock().unwrap();
        state.directories = ids
            .into_iter()
            .map(|id| {
                let copy = copies.get(&id);
                DirectoryView {
                    // Queued shows as running: another directory may be slow.
                    updating: updates.wanted.contains_key(&id) || updates.running.as_ref() == Some(&id),
                    updated_ms: copy.map(|c| c.0),
                    count: copy.map_or(0, |c| c.1),
                    error: updates.errors.get(&id).cloned(),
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

    /// Adds the directory (blank or unknown id) or replaces it. `password` None or blank keeps the stored one. Anything but a new name starts an update.
    /// On an error nothing changed, except `errors.savePassword` after a change of server or user name: saved, without a password.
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
        let store_typed = || match &typed {
            Some(password) => self.secrets.set(&key, password).map_err(secret_error),
            None => Ok(()),
        };
        let moved = self.cfg.lock().unwrap().directories.iter().any(|o| o.id == d.id && (&o.server, &o.username) != (&d.server, &d.username));
        // A crash in between must never leave a password with a server it was not typed for: at worst it is missing.
        if moved {
            self.secrets.delete(&key).map_err(secret_error)?;
        } else {
            store_typed()?;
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
        if saved.is_err() && (moved || typed.is_some()) && !previous.is_some_and(|old| self.secrets.set(&key, &old).is_ok()) {
            // Better none than one for settings that were not saved.
            if let Err(e) = self.secrets.delete(&key) {
                eprintln!("secrets: {e}");
            }
        }
        let old = saved?;
        let stored = if moved { store_typed() } else { Ok(()) };
        let same = old.is_some_and(|old| Directory { name: d.name.clone(), ..old } == d);
        if typed.is_some() || !same {
            updates.forget(&d.id);
            updates.want(d.id);
            let _ = self.wake.send(());
        }
        self.sync_views(&updates);
        stored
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
        if let Err(e) = self.secrets.delete(&secret_key(id)) {
            eprintln!("secrets: {e}");
        }
        updates.forget(id);
        self.change_copies(|copies| copies.retain(|c| c.id != id));
        self.sync_views(&updates);
        Ok(())
    }

    /// Asks for an update, even when the sign-in was refused; nothing to do while one runs.
    pub fn update_directory(&self, id: &str) {
        let mut updates = self.updates.lock().unwrap();
        if updates.running.as_deref() != Some(id) {
            updates.want(id.into());
            let _ = self.wake.send(());
            self.sync_views(&updates);
        }
    }

    /// Asks for an update of every directory, except those whose sign-in was refused: at start, every hour and when the network changes.
    pub fn want_all(&self) {
        let mut updates = self.updates.lock().unwrap();
        let ids: Vec<String> = self.cfg.lock().unwrap().directories.iter().map(|d| d.id.clone()).filter(|id| !updates.refused.contains(id)).collect();
        updates.wanted.extend(ids.into_iter().map(|id| (id, true)));
        let _ = self.wake.send(());
        self.sync_views(&updates);
    }

    /// Asks for the second tries due at `now`.
    fn want_retries(&self, now: Instant) {
        let mut updates = self.updates.lock().unwrap();
        let due: Vec<String> = updates.retries.iter().filter(|(_, at)| **at <= now).map(|(id, _)| id.clone()).collect();
        updates.retries.retain(|_, at| *at > now);
        due.into_iter().for_each(|id| updates.want(id));
        self.sync_views(&updates);
    }

    fn next_retry(&self) -> Option<Instant> {
        self.updates.lock().unwrap().retries.values().min().copied()
    }

    /// Takes the next wanted update, with the settings and the password of now.
    fn begin_update(&self) -> Option<Job> {
        let mut updates = self.updates.lock().unwrap();
        let (directory, automatic) = loop {
            let (id, automatic) = updates.wanted.pop_first()?;
            let found = self.cfg.lock().unwrap().directories.iter().find(|d| d.id == id).cloned();
            if let Some(directory) = found {
                break (directory, automatic);
            }
        };
        let server = self.directory_login(&directory, None).ok().map(|login| Server { host: directory.server.clone(), login });
        updates.running = Some(directory.id.clone());
        updates.retries.remove(&directory.id);
        self.sync_views(&updates);
        Some(Job { server, automatic, directory })
    }

    /// Keeps the result of an update, unless the directory was deleted or changed meanwhile. True when its contacts changed.
    fn finish_update(&self, job: &Job, result: Result<Vec<Contact>, Failure>) -> bool {
        let id = &job.directory.id;
        let mut updates = self.updates.lock().unwrap();
        if updates.running.take().as_ref() != Some(id) {
            return false;
        }
        let refused = matches!(result, Err(Failure::NoPassword | Failure::Folder(_, EwsError::Http(HttpError::Auth))));
        let signed_in = matches!(result, Ok(_) | Err(Failure::Folder(_, EwsError::Server(_))));
        if job.automatic && matches!(result, Err(Failure::Folder(_, EwsError::Http(HttpError::Unreachable | HttpError::Timeout)))) {
            updates.retries.insert(id.clone(), Instant::now() + RETRY);
        }
        let changed = match result {
            Ok(contacts) => {
                updates.errors.remove(id);
                let new = DirectoryCopy { id: id.clone(), updated_ms: now_ms(), contacts };
                self.change_copies(|copies| match copies.iter_mut().find(|c| c.id == *id) {
                    Some(slot) => {
                        let changed = slot.contacts != new.contacts;
                        *slot = new;
                        changed
                    }
                    None => {
                        copies.push(new);
                        true
                    }
                })
            }
            Err(e) => {
                eprintln!("directories: update of {id} failed: {}", e.cause());
                updates.errors.insert(id.clone(), e.text());
                false
            }
        };
        if refused {
            updates.refused.insert(id.clone());
            // Asked for by a network change meanwhile: it would be refused again.
            updates.wanted.remove(id);
        } else if signed_in {
            updates.refused.remove(id);
        }
        self.sync_views(&updates);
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
}

#[cfg(test)]
mod tests {
    use super::ews::tests::{item, page, refused, Fake};
    use super::*;
    use crate::app::tests::{app, cfg, contact};
    use crate::model::state::HistoryEntry;
    use crate::store::{Config, DirectoryFolder, MemSecrets, Secrets};
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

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
        app.all_contacts().into_iter().map(|c| c.last_name).collect()
    }

    fn wanted(app: &App) -> Vec<String> {
        app.updates.lock().unwrap().wanted.keys().cloned().collect()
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
                error: Some("More : Dossier introuvable : rechargez la liste des dossiers".into()),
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
        assert_eq!(fetch(&fake, &d).unwrap_err().text(), t("directories.errors.auth"));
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
        // Neither a new name nor a server that could not be reached says the password is right.
        app.save_directory(Directory { name: "Renamed".into(), ..d.clone() }, None).unwrap();
        for e in [HttpError::Unreachable, HttpError::Status(503)] {
            app.want_all();
            assert!(wanted(&app).is_empty());
            app.update_directory("d");
            update(&app, vec![Err(e)]);
        }
        app.want_all();
        assert!(wanted(&app).is_empty());
        // Signed in, even to be refused a folder.
        for answers in [vec![Ok(refused("ErrorAccessDenied"))], vec![answer(&[]), answer(&[])]] {
            app.update_directory("d");
            update(&app, answers);
            app.want_all();
            refuse();
        }
        // New settings or a new password.
        app.save_directory(d.clone(), Some("new".into())).unwrap();
        refuse();
        d.folders.pop();
        app.save_directory(d, None).unwrap();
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
                assert!(state.iter().all(|v| v.updating && v.error.is_none() && v.updated_ms.is_none()), "{i}");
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
        assert_eq!(loaded[0].contacts[0].last_name, "Alice");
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
    fn history_finds_names_in_every_form_of_a_number() {
        let (app, _dir) = app(config(directory("d")));
        app.contacts.lock().unwrap().list = vec![contact("1", "a", "Local", "0211234567"), contact("2", "a", "Unused", "30")];
        app.want_all();
        update(&app, vec![answer(&[("Remote", "079 111 22 33")])]);
        for remote in ["0041211234567", "+41791112233", "99"] {
            let entry = HistoryEntry {
                key: "a".into(),
                remote: remote.into(),
                name: "saved".into(),
                incoming: true,
                answered: true,
                at_ms: 0,
                duration_s: 0,
                busy: false,
            };
            store::append_history(&app.dir, &entry).unwrap();
        }
        assert_eq!(app.history().into_iter().map(|e| e.name).collect::<Vec<_>>(), ["Local", "Remote", "saved"]);
    }

    #[test]
    fn directory_contacts_are_read_only() {
        let (app, _dir) = app(config(directory("d")));
        app.sync_directories();
        app.want_all();
        update(&app, vec![answer(&[("Alice", "21")])]);
        let names = |list: Vec<Contact>| list.into_iter().map(|c| c.last_name).collect::<Vec<_>>();
        assert_eq!(names(app.save_contact(contact("", "a", "Local", "30")).unwrap()), ["Local", "Alice"]);
        assert_eq!(names(app.save_contact(contact("d:0", "a", "Edited", "31")).unwrap()), ["Local", "Alice"]);
        // Gone since the window read its list: not turned into a local contact either.
        assert_eq!(names(app.save_contact(contact("d:9", "a", "Edited", "31")).unwrap()), ["Local", "Alice"]);
        assert_eq!(names(app.delete_contacts(&HashSet::from(["d:0".into()])).unwrap()), ["Local", "Alice"]);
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

    /// Notes the server in accounts.json at each change of a password: what a crash at that moment would leave.
    struct Watched {
        inner: MemSecrets,
        dir: PathBuf,
        log: Arc<Mutex<Vec<String>>>,
        full: bool,
        /// Credential Manager unavailable.
        locked: bool,
    }

    impl Watched {
        fn note(&self, what: &str) {
            let server = store::load(&self.dir).directories.first().map(|d| d.server.clone()).unwrap_or_default();
            self.log.lock().unwrap().push(format!("{what} {server}"));
        }
    }

    impl Secrets for Watched {
        fn get(&self, key: &str) -> Option<String> {
            self.inner.get(key).filter(|_| !self.locked)
        }
        fn set(&self, key: &str, pw: &str) -> Result<(), String> {
            self.note("set");
            if self.full {
                return Err("full".into());
            }
            self.inner.set(key, pw)
        }
        fn delete(&self, key: &str) -> Result<(), String> {
            self.note("delete");
            if self.locked {
                return Err("locked".into());
            }
            self.inner.delete(key)
        }
    }

    /// `config(user)` on disk with the password "old".
    fn watched(full: bool, locked: bool) -> (App, tempfile::TempDir, Arc<Mutex<Vec<String>>>) {
        let (mut app, dir) = app(config(with_user("d", "user")));
        store::save(&app.dir, &app.cfg.lock().unwrap()).unwrap();
        let (inner, log) = (MemSecrets::default(), Arc::default());
        inner.set("directory:d", "old").unwrap();
        app.secrets = Box::new(Watched {
            inner,
            dir: app.dir.clone(),
            log: Arc::clone(&log),
            full,
            locked,
        });
        app.sync_directories();
        (app, dir, log)
    }

    fn moved() -> Directory {
        Directory {
            server: "other.example.com".into(),
            ..with_user("d", "user")
        }
    }

    #[test]
    fn new_password_is_never_paired_with_the_old_server() {
        let (app, _dir, log) = watched(false, false);
        app.save_directory(moved(), Some("new".into())).unwrap();
        assert_eq!(*log.lock().unwrap(), ["delete mail.example.com", "set other.example.com"]);
        assert_eq!(app.secrets.get("directory:d").as_deref(), Some("new"));
    }

    #[test]
    fn unstored_password_is_reported_and_missing() {
        let (app, _dir, _log) = watched(true, false);
        assert_eq!(app.save_directory(moved(), Some("new".into())), Err(t("errors.savePassword")));
        assert_eq!(store::load(&app.dir).directories, [moved()]);
        assert_eq!(app.secrets.get("directory:d"), None);
        let job = app.begin_update().unwrap();
        assert!(job.server.is_none());
        app.finish_update(&job, Err(Failure::NoPassword));
        assert_eq!(view(&app, "d").error, Some(t("registration.missingPassword")));
        app.want_all();
        assert!(wanted(&app).is_empty(), "as a refused sign-in");
        // Same server and user, or a new directory: nothing is saved without its password.
        let (app, _dir, _log) = watched(true, false);
        for d in [with_user("d", "user"), with_user("", "user")] {
            let d = Directory { name: "Renamed".into(), ..d };
            assert_eq!(app.save_directory(d, Some("new".into())), Err(t("errors.savePassword")));
        }
        assert_eq!(store::load(&app.dir).directories, [with_user("d", "user")]);
        assert_eq!(app.secrets.get("directory:d").as_deref(), Some("old"));
    }

    #[test]
    fn locked_vault_refuses_another_server() {
        let (app, _dir, _log) = watched(false, true);
        let session = Directory { username: None, ..moved() };
        for (d, password) in [(moved(), Some("new".to_string())), (session, None)] {
            assert_eq!(app.save_directory(d, password), Err(t("errors.savePassword")));
        }
        assert_eq!(store::load(&app.dir).directories, [with_user("d", "user")]);
        assert_eq!(app.cfg.lock().unwrap().directories, [with_user("d", "user")]);
        assert!(wanted(&app).is_empty());
        // A removal goes on.
        app.delete_directory("d").unwrap();
        assert!(store::load(&app.dir).directories.is_empty());
    }

    #[test]
    fn queued_update_shows_at_once() {
        let mut c = config(directory("d"));
        c.directories.push(directory("e"));
        let (app, _dir) = app(c);
        app.sync_directories();
        app.update_directory("d");
        let running = app.begin_update().unwrap();
        app.update_directory("e");
        assert!(view(&app, "d").updating && view(&app, "e").updating);
        // Queued once, running once: neither is doubled.
        app.update_directory("d");
        app.update_directory("e");
        assert_eq!(wanted(&app), ["e"]);
        app.finish_update(&running, Ok(vec![]));
        assert!(!view(&app, "d").updating && view(&app, "e").updating);
        update(&app, vec![answer(&[])]);
        assert!(app.begin_update().is_none());
    }

    #[test]
    fn changed_settings_clear_the_old_error() {
        let (app, _dir) = app(config(directory("d")));
        app.sync_directories();
        app.update_directory("d");
        update(&app, vec![Err(HttpError::Certificate)]);
        let renamed = Directory { name: "Renamed".into(), ..directory("d") };
        app.save_directory(renamed, None).unwrap();
        assert_eq!(view(&app, "d").error, Some(t("directories.errors.certificate")), "nothing is tried again");
        app.save_directory(Directory { username: None, ..moved() }, None).unwrap();
        assert_eq!(view(&app, "d").error, None);
    }

    #[test]
    fn update_after_a_save_takes_the_new_server_and_password() {
        let (app, _dir) = app(config(with_user("d", "user")));
        app.secrets.set("directory:d", "old").unwrap();
        app.sync_directories();
        app.update_directory("d");
        let late = app.begin_update().unwrap();
        app.save_directory(moved(), Some("new".into())).unwrap();
        app.finish_update(&late, Ok(vec![]));
        let server = app.begin_update().unwrap().server.unwrap();
        assert_eq!((server.host.as_str(), server.login), ("other.example.com", Some(("user".into(), "new".into()))));
    }

    #[test]
    fn leftover_password_is_not_used() {
        let (app, _dir) = app(config(directory("d")));
        app.secrets.set("directory:d", "leftover").unwrap();
        assert_eq!(app.save_directory(with_user("d", "user"), None), Err(t("directories.errors.password")));
        assert_eq!(app.directory_server(with_user("d", "user"), None).err(), Some(t("directories.errors.password")));
    }

    #[test]
    fn failure_names_the_folder_only_when_it_is_about_it() {
        let text = |answer| fetch(&Fake::new(vec![answer]), &directory("d")).unwrap_err().text();
        assert_eq!(text(Ok(refused("ErrorAccessDenied"))), "Phones : Accès refusé à ce dossier");
        assert_eq!(text(Ok("<html/>".into())), format!("Phones : {}", t("directories.errors.invalid")));
        assert_eq!(text(Err(HttpError::TooLarge)), format!("Phones : {}", t("directories.errors.tooLarge")));
        assert_eq!(text(Err(HttpError::Status(503))), "Erreur du serveur (HTTP 503)");
        assert_eq!(text(Err(HttpError::Other(12157))), "Erreur du serveur (WinHTTP 12157)");
        for (e, key) in [(HttpError::Unreachable, "unreachable"), (HttpError::Certificate, "certificate"), (HttpError::Timeout, "timeout"), (HttpError::Auth, "auth")] {
            assert_eq!(text(Err(e)), t(&format!("directories.errors.{key}")));
        }
    }

    #[test]
    fn unreachable_server_is_retried_once() {
        let (app, _dir) = app(config(directory("d")));
        app.sync_directories();
        let soon = || Instant::now() + RETRY;
        app.want_all();
        assert_eq!(app.next_retry(), None);
        // A network not up yet may also drop the packets.
        update(&app, vec![Err(HttpError::Timeout)]);
        assert!(app.next_retry().is_some_and(|at| at <= soon()));
        app.want_retries(Instant::now());
        assert!(wanted(&app).is_empty(), "not yet");
        app.want_retries(soon());
        assert_eq!((wanted(&app), app.next_retry()), (vec!["d".to_string()], None));
        update(&app, vec![Err(HttpError::Unreachable)]);
        assert_eq!(app.next_retry(), None, "once");
        // Neither for another failure nor by hand.
        app.want_all();
        update(&app, vec![Err(HttpError::Certificate)]);
        app.update_directory("d");
        update(&app, vec![Err(HttpError::Unreachable)]);
        assert_eq!(app.next_retry(), None);
        // An update run meanwhile takes its place.
        app.want_all();
        update(&app, vec![Err(HttpError::Unreachable)]);
        app.update_directory("d");
        update(&app, vec![answer(&[])]);
        assert_eq!(app.next_retry(), None);
    }

    #[test]
    fn network_change_during_an_update() {
        let (app, _dir) = app(config(with_user("d", "user")));
        app.secrets.set("directory:d", "old").unwrap();
        app.sync_directories();
        app.want_all();
        // The new update keeps its own retry.
        let running = app.begin_update().unwrap();
        app.want_all();
        app.finish_update(&running, fetch(&Fake::new(vec![Err(HttpError::Unreachable)]), &running.directory));
        update(&app, vec![Err(HttpError::Unreachable)]);
        assert!(app.next_retry().is_some());
        // But a sign-in refused meanwhile cancels it.
        app.want_all();
        let running = app.begin_update().unwrap();
        app.want_all();
        app.finish_update(&running, fetch(&Fake::new(vec![Err(HttpError::Auth)]), &running.directory));
        assert!(wanted(&app).is_empty() && !view(&app, "d").updating);
    }
}
