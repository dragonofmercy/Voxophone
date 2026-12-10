use super::ffi::PjShim;
use super::{AccId, AudioDevice, CallId, CallPhase, SipCommand, SipEvent};
use crate::i18n::t;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Owned copy of a shim `vox_event`.
pub struct ShimEvent {
    pub kind: i32,
    pub acc: i32,
    pub call: i32,
    pub code: i32,
    pub state: i32,
    pub text: String,
    pub remote: String,
}

/// Seam over the C shim: one method per `vox_*` call the engine uses. Errors are `pj_status_t` codes.
pub trait Shim: Send {
    fn init(&mut self, port: u16, sink: Box<dyn Fn(ShimEvent) + Send>) -> Result<(), i32>;
    fn destroy(&mut self);
    fn add_account(&mut self, display: &str, user: &str, auth_user: Option<&str>, password: &str, server: &str) -> Result<AccId, i32>;
    fn remove_account(&mut self, acc: AccId) -> Result<(), i32>;
    fn reregister_all(&mut self) -> Result<(), i32>;
    fn hangup_all(&mut self);
    fn call_count(&self) -> usize;
    fn audio_devices(&self) -> Vec<AudioDevice>;
    fn set_audio_devs(&mut self, capture: i32, playback: i32) -> Result<(), i32>;
    /// Call capture and playback levels, 1.0 = unchanged.
    fn set_levels(&mut self, capture: f32, playback: f32) -> Result<(), i32>;
    /// Noise suppression of the call microphone.
    fn set_denoise(&mut self, on: bool) -> Result<(), i32>;
    fn make_call(&mut self, acc: AccId, uri: &str) -> Result<CallId, i32>;
    fn answer(&mut self, call: CallId, code: u16) -> Result<(), i32>;
    fn hangup(&mut self, call: CallId) -> Result<(), i32>;
    fn hold(&mut self, call: CallId, on: bool) -> Result<(), i32>;
    fn mute(&mut self, call: CallId, on: bool) -> Result<(), i32>;
    fn dtmf(&mut self, call: CallId, digits: &str) -> Result<(), i32>;
    fn play_waiting_beep(&mut self) -> Result<(), i32>;
    /// Short local DTMF tone of a keypad key in the playback device.
    fn play_key_tone(&mut self, digit: char) -> Result<(), i32>;
    /// Blind transfer: REFER `call` to `uri`.
    fn xfer(&mut self, call: CallId, uri: &str) -> Result<(), i32>;
    /// Attended transfer: REFER `call` to the remote party of `dest`, replacing `dest`.
    fn xfer_replaces(&mut self, call: CallId, dest: CallId) -> Result<(), i32>;
    /// Dialog-event (BLF) subscription to `uri` through `acc`, or presence when `presence`; returns the pjsua buddy id.
    fn watch(&mut self, acc: AccId, uri: &str, presence: bool) -> Result<BuddyId, i32>;
    /// Unsubscribes and deletes the buddy.
    fn unwatch(&mut self, buddy: BuddyId) -> Result<(), i32>;
}

pub type BuddyId = i32;

/// Dialed text as the user typed it, minus spaces and dots ("06 12.34.56.78" -> "0612345678").
pub fn normalize_dial(input: &str) -> String {
    input.chars().filter(|c| !c.is_whitespace() && *c != '.').collect()
}

/// SIP URI for a dialed input on an account's server; an input that already is a `sip:` URI is kept.
pub fn call_uri(input: &str, server: &str) -> String {
    let input = input.trim();
    if input.starts_with("sip:") {
        input.to_string()
    } else {
        format!("sip:{}@{server}", normalize_dial(input))
    }
}

/// Directed pickup of the call ringing on `ext` (the prefix is `**` on FreePBX).
pub fn pickup_uri(prefix: &str, ext: &str, server: &str) -> String {
    call_uri(&format!("{prefix}{ext}"), server)
}

enum Msg {
    Cmd(SipCommand),
    Shim(ShimEvent),
}

/// Handle on the SIP thread. Dropping it shuts the thread down too.
pub struct SipEngine {
    tx: Sender<Msg>,
    thread: Option<JoinHandle<()>>,
}

impl SipEngine {
    pub fn start(local_port: u16, events: Sender<SipEvent>) -> Result<SipEngine, String> {
        Self::start_with(Box::new(PjShim), local_port, events)
    }

    pub(crate) fn start_with(mut shim: Box<dyn Shim>, local_port: u16, events: Sender<SipEvent>) -> Result<SipEngine, String> {
        let (tx, rx) = channel();
        let (ready_tx, ready_rx) = channel();
        let sink_tx = tx.clone();
        let thread = std::thread::Builder::new()
            .name("sip".into())
            .spawn(move || {
                // pjsua is created on this thread, which thereby becomes a registered PJSIP thread.
                let sink = Box::new(move |e| {
                    let _ = sink_tx.send(Msg::Shim(e));
                });
                if let Err(st) = shim.init(local_port, sink) {
                    let _ = ready_tx.send(Err(format!("PJSIP init failed (status {st})")));
                    return;
                }
                let _ = ready_tx.send(Ok(()));
                Engine {
                    shim,
                    events,
                    accounts: HashMap::new(),
                    calls: HashMap::new(),
                    consults: HashMap::new(),
                    watches: HashMap::new(),
                }
                .run(rx);
            })
            .map_err(|e| e.to_string())?;
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(SipEngine { tx, thread: Some(thread) }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => {
                let _ = thread.join();
                Err("SIP thread died during init".into())
            }
        }
    }

    pub fn send(&self, cmd: SipCommand) {
        let _ = self.tx.send(Msg::Cmd(cmd));
    }

    /// Hangs up, unregisters and destroys pjsua; returns within about 1 s even if the server does not answer, provided the server is an IP address (pjsua resolves hostnames synchronously).
    pub fn shutdown(self) {
        drop(self);
    }
}

impl Drop for SipEngine {
    fn drop(&mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = self.tx.send(Msg::Cmd(SipCommand::Shutdown));
            let _ = thread.join();
        }
    }
}

/// State owned by the SIP thread.
struct Engine {
    shim: Box<dyn Shim>,
    events: Sender<SipEvent>,
    /// Persistent account key -> (pjsua account id, server).
    accounts: HashMap<String, (AccId, String)>,
    /// Live calls -> (true while an incoming call has not been answered yet, the account's server).
    calls: HashMap<CallId, (bool, String)>,
    /// Attended transfers in progress: held call -> consult call, both hung up once the transfer succeeds.
    consults: HashMap<CallId, CallId>,
    /// BLF subscriptions: pjsua buddy -> (account key, watched extension, presence). Two per extension: dialog and presence.
    watches: HashMap<BuddyId, (String, String, bool)>,
}

impl Engine {
    fn run(mut self, rx: Receiver<Msg>) {
        while let Ok(msg) = rx.recv() {
            match msg {
                Msg::Cmd(SipCommand::Shutdown) => break,
                Msg::Cmd(cmd) => self.command(cmd),
                Msg::Shim(ev) => self.event(ev),
            }
        }
        self.shutdown();
    }

    fn command(&mut self, cmd: SipCommand) {
        match cmd {
            SipCommand::AddAccount { key, cfg, password } => {
                self.remove(&key);
                match self.shim.add_account(&cfg.display_name, &cfg.extension, cfg.auth_user.as_deref(), &password, &cfg.server) {
                    Ok(acc) => {
                        self.accounts.insert(key, (acc, cfg.server));
                    }
                    Err(_) => {
                        // pj status codes are not SIP codes: 0 makes the UI say "Serveur injoignable".
                        let _ = self.events.send(SipEvent::Registration { key, code: 0, active: false });
                    }
                }
            }
            SipCommand::RemoveAccount(key) => self.remove(&key),
            SipCommand::ListAudioDevices(reply) => {
                let _ = reply.send(self.shim.audio_devices());
            }
            SipCommand::SetAudioDevices { capture, playback } => {
                let devices = self.shim.audio_devices();
                // None, or a device that disappeared, means the Windows default (-1).
                let index = |name: Option<String>, want: fn(&AudioDevice) -> bool| name.and_then(|n| devices.iter().position(|d| want(d) && d.name == n)).map_or(-1, |i| i as i32);
                let (capture, playback) = (index(capture, |d| d.input), index(playback, |d| d.output));
                if let Err(st) = self.shim.set_audio_devs(capture, playback) {
                    eprintln!("sip: set audio devices failed (status {st})");
                }
            }
            SipCommand::SetVolumes { mic, speaker } => {
                let level = |p| crate::store::volume_level(p, crate::store::MAX_CALL_VOLUME);
                if let Err(st) = self.shim.set_levels(level(mic), level(speaker)) {
                    eprintln!("sip: set volumes failed (status {st})");
                }
            }
            SipCommand::SetNoiseSuppression(on) => log_err("set denoise", self.shim.set_denoise(on)),
            SipCommand::NetworkChanged => {
                if let Err(st) = self.shim.reregister_all() {
                    eprintln!("sip: re-register failed (status {st})");
                }
            }
            SipCommand::MakeCall { key, uri } => {
                let remote = if uri.trim().starts_with("sip:") { uri.trim().to_string() } else { normalize_dial(&uri) };
                let placed = match self.accounts.get(&key) {
                    Some((acc, server)) => self.shim.make_call(*acc, &call_uri(&uri, server)).map(|call| (call, server.clone())),
                    None => Err(0),
                };
                match placed {
                    Ok((call, server)) => {
                        self.calls.insert(call, (false, server));
                        let _ = self.events.send(SipEvent::Outgoing { key, call, remote });
                    }
                    Err(st) => {
                        eprintln!("sip: make call failed (status {st})");
                        let _ = self.events.send(SipEvent::CallFailed { key, remote, code: 0 });
                    }
                }
            }
            SipCommand::Answer(call) => {
                if let Some((unanswered, _)) = self.calls.get_mut(&call) {
                    *unanswered = false;
                }
                log_err("answer", self.shim.answer(call, 200));
            }
            SipCommand::Hangup(call) => {
                // An incoming call not answered yet is declined (486), anything else gets a BYE/CANCEL.
                let result = if self.calls.get(&call).is_some_and(|(unanswered, _)| *unanswered) {
                    self.shim.answer(call, 486)
                } else {
                    self.shim.hangup(call)
                };
                log_err("hangup", result);
            }
            SipCommand::Hold(call, on) => {
                if let Err(st) = self.shim.hold(call, on) {
                    // The real hold state only changes through Held events, so the user must learn the request failed.
                    eprintln!("sip: hold failed (status {st})");
                    let _ = self.events.send(SipEvent::MediaError { call, text: t("call.holdFailed") });
                }
            }
            SipCommand::Mute(call, on) => {
                let event = match self.shim.mute(call, on) {
                    Ok(()) => SipEvent::Muted { call, muted: on },
                    Err(st) => {
                        eprintln!("sip: mute failed (status {st})");
                        let text = if on { t("call.muteFailed") } else { t("call.unmuteFailed") };
                        SipEvent::MediaError { call, text }
                    }
                };
                let _ = self.events.send(event);
            }
            SipCommand::Dtmf(call, digits) => log_err("dtmf", self.shim.dtmf(call, &digits)),
            SipCommand::KeyTone(digit) if matches!(digit, '0'..='9' | '*' | '#') => log_err("key tone", self.shim.play_key_tone(digit)),
            SipCommand::KeyTone(_) => {}
            SipCommand::BlindTransfer(call, target) => {
                let result = match self.calls.get(&call) {
                    Some((_, server)) => self.shim.xfer(call, &call_uri(&target, server)),
                    None => Err(0),
                };
                self.transfer_sent(call, result);
            }
            SipCommand::CompleteAttended { held, consult } => {
                let result = self.shim.xfer_replaces(held, consult);
                if result.is_ok() {
                    self.consults.insert(held, consult);
                }
                self.transfer_sent(held, result);
            }
            SipCommand::Watch { key, extensions } => self.watch(&key, &extensions),
            SipCommand::Shutdown => {}
        }
    }

    /// Makes `key`'s subscriptions match `extensions`: drops the ones no longer listed, subscribes to the new ones.
    fn watch(&mut self, key: &str, extensions: &[String]) {
        let Some((acc, server)) = self.accounts.get(key).cloned() else {
            eprintln!("sip: watch on unknown account");
            return;
        };
        self.unwatch(|k, ext| k == key && !extensions.contains(&ext.to_string()));
        for ext in extensions {
            // Dialog for ringing/busy, presence for unregistered: Asterisk 13 reports both idle and unregistered as a terminated dialog.
            for presence in [false, true] {
                if self.watches.values().any(|(k, e, p)| k == key && e == ext && *p == presence) {
                    continue;
                }
                match self.shim.watch(acc, &call_uri(ext, &server), presence) {
                    Ok(buddy) => {
                        self.watches.insert(buddy, (key.into(), ext.clone(), presence));
                    }
                    Err(st) => eprintln!("sip: watch failed (status {st})"),
                }
            }
        }
    }

    /// The (account key, extension) of a watch NOTIFY; None for a buddy already unwatched, or reused for another URI or kind.
    fn watched(&self, buddy: BuddyId, uri: &str, presence: bool) -> Option<(String, String)> {
        let (key, ext, p) = self.watches.get(&buddy)?;
        let server = &self.accounts.get(key)?.1;
        (*p == presence && call_uri(ext, server) == uri).then(|| (key.clone(), ext.clone()))
    }

    /// Unsubscribes every watch `f` selects, by buddy id (pjsua needs the account alive while its buddies exist).
    fn unwatch(&mut self, f: impl Fn(&str, &str) -> bool) {
        let mut gone: Vec<BuddyId> = self.watches.iter().filter(|(_, (k, e, _))| f(k, e)).map(|(b, _)| *b).collect();
        gone.sort_unstable();
        for buddy in gone {
            self.watches.remove(&buddy);
            log_err("unwatch", self.shim.unwatch(buddy));
        }
    }

    /// A REFER that could not even be sent never gets a transfer status: tell the user here.
    fn transfer_sent(&self, call: CallId, result: Result<(), i32>) {
        if let Err(st) = result {
            eprintln!("sip: transfer failed (status {st})");
            let _ = self.events.send(SipEvent::MediaError { call, text: t("call.transferFailed") });
        }
    }

    fn remove(&mut self, key: &str) {
        if let Some((acc, _)) = self.accounts.remove(key) {
            self.unwatch(|k, _| k == key);
            let _ = self.shim.remove_account(acc);
            // pjsua's own un-REGISTER report would find no key any more, so say it here (200 + inactive = "Off" in model::state).
            let _ = self.events.send(SipEvent::Registration { key: key.into(), code: 200, active: false });
        }
    }

    fn key_of(&self, acc: AccId) -> Option<String> {
        self.accounts.iter().find(|(_, (a, _))| *a == acc).map(|(k, _)| k.clone())
    }

    fn event(&mut self, ev: ShimEvent) {
        let code = u16::try_from(ev.code).unwrap_or(0);
        match ev.kind {
            // No account key (e.g. being removed): nobody would see it, so decline instead of ringing forever.
            EV_INCOMING if self.key_of(ev.acc).is_none() => log_err("decline", self.shim.answer(ev.call, 486)),
            EV_INCOMING => {
                // Every incoming call rings (180), never an automatic 486; a call on top of another one gets the waiting beep.
                let waiting = !self.calls.is_empty();
                let server = self.accounts.values().find(|(a, _)| *a == ev.acc).map(|(_, s)| s.clone()).unwrap_or_default();
                self.calls.insert(ev.call, (true, server));
                log_err("ringing", self.shim.answer(ev.call, 180));
                if waiting {
                    log_err("waiting beep", self.shim.play_waiting_beep());
                }
            }
            EV_CALL_STATE if call_phase(ev.state) == Some(CallPhase::Disconnected) => {
                self.calls.remove(&ev.call);
                // pjsua reuses call ids: a stale pair must not hang up an unrelated call later.
                self.consults.retain(|held, consult| *held != ev.call && *consult != ev.call);
            }
            // The shim only reports final transfer statuses; on success the transferor's legs still up are hung up.
            EV_TRANSFER => {
                let consult = self.consults.remove(&ev.call);
                if (200..300).contains(&code) {
                    for call in std::iter::once(ev.call).chain(consult) {
                        if self.calls.contains_key(&call) {
                            log_err("hangup after transfer", self.shim.hangup(call));
                        }
                    }
                }
            }
            _ => {}
        }
        let event = match ev.kind {
            EV_REG => self.key_of(ev.acc).map(|key| SipEvent::Registration { key, code, active: ev.state != 0 }),
            EV_INCOMING => self.key_of(ev.acc).map(|key| SipEvent::Incoming { key, call: ev.call, remote: ev.remote }),
            EV_CALL_STATE => call_phase(ev.state).map(|state| SipEvent::CallState { call: ev.call, state, code }),
            EV_MEDIA_ERROR => Some(SipEvent::MediaError { call: ev.call, text: t(&ev.text) }),
            EV_TRANSFER => Some(SipEvent::Transfer { call: ev.call, code }),
            EV_HELD => Some(SipEvent::Held { call: ev.call, held: ev.state != 0 }),
            EV_MWI => self.key_of(ev.acc).map(|key| SipEvent::Mwi { key, body: ev.text }),
            // `call` carries the buddy id and `remote` its URI: a NOTIFY racing an unwatch finds no entry, or a reused id with another URI, and is dropped.
            EV_BLF => self.watched(ev.call, &ev.remote, false).map(|(key, extension)| SipEvent::BlfNotify { key, extension, body: ev.text }),
            EV_PRESENCE => self.watched(ev.call, &ev.remote, true).map(|(key, extension)| SipEvent::Presence {
                key,
                extension,
                online: (ev.state >= 0).then_some(ev.state == 1),
            }),
            _ => None,
        };
        if let Some(event) = event {
            let _ = self.events.send(event);
        }
    }

    fn shutdown(mut self) {
        self.shim.hangup_all();
        let deadline = Instant::now() + Duration::from_secs(1);
        while self.shim.call_count() > 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        // Sends the un-SUBSCRIBEs and un-REGISTERs without waiting; destroy then skips the network entirely.
        self.unwatch(|_, _| true);
        for (_, (acc, _)) in self.accounts.drain() {
            let _ = self.shim.remove_account(acc);
        }
        self.shim.destroy();
    }
}

fn log_err(what: &str, result: Result<(), i32>) {
    if let Err(st) = result {
        eprintln!("sip: {what} failed (status {st})");
    }
}

// vox_event kinds, see pjsip/vox.h.
const EV_REG: i32 = 1;
const EV_INCOMING: i32 = 2;
const EV_CALL_STATE: i32 = 3;
const EV_MEDIA_ERROR: i32 = 4;
const EV_TRANSFER: i32 = 5;
const EV_BLF: i32 = 6;
const EV_HELD: i32 = 7;
const EV_MWI: i32 = 8;
const EV_PRESENCE: i32 = 9;

/// Maps `pjsip_inv_state` (NULL = 0 has no phase).
fn call_phase(state: i32) -> Option<CallPhase> {
    Some(match state {
        1 => CallPhase::Calling,
        2 => CallPhase::Ringing,
        3 => CallPhase::Early,
        4 => CallPhase::Connecting,
        5 => CallPhase::Confirmed,
        6 => CallPhase::Disconnected,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sip::fake::FakeShim;
    use crate::sip::AccountCfg;
    use std::sync::mpsc::channel;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    /// pjsua is a process-wide singleton: tests using the real shim run one at a time.
    static PJSUA: Mutex<()> = Mutex::new(());

    /// Real engine on the null sound device: unit tests never open the sound card.
    fn real_engine(tx: Sender<SipEvent>) -> SipEngine {
        std::env::set_var("VOX_NULL_AUDIO", "1");
        SipEngine::start(0, tx).expect("engine starts")
    }

    #[test]
    fn starts_and_shuts_down_without_accounts() {
        let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
        let (tx, _rx) = channel();
        real_engine(tx).shutdown();
    }

    #[test]
    fn null_audio_keeps_sound_card_closed() {
        let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
        let (tx, _rx) = channel();
        let engine = real_engine(tx);
        let (reply, devices) = channel();
        engine.send(SipCommand::ListAudioDevices(reply));
        devices.recv().unwrap(); // the engine is initialized and idle
        let open = crate::sip::ffi::snd_is_active();
        engine.shutdown();
        assert!(!open, "a real sound device was opened");
    }

    fn cfg() -> AccountCfg {
        AccountCfg {
            display_name: "Test".into(),
            extension: "9999".into(),
            auth_user: None,
            server: "127.0.0.1:1".into(),
        }
    }

    fn add(engine: &SipEngine) {
        engine.send(SipCommand::AddAccount {
            key: "test".into(),
            cfg: cfg(),
            password: "secret".into(),
        });
    }

    /// Runs `f` against an engine over the recording fake, shuts down, returns the call log.
    fn with_fake(fake: FakeShim, f: impl FnOnce(&SipEngine, &Receiver<SipEvent>)) -> Vec<String> {
        let calls = fake.calls.clone();
        let (tx, rx) = channel();
        let engine = SipEngine::start_with(Box::new(fake), 0, tx).expect("engine starts");
        f(&engine, &rx);
        engine.shutdown();
        let log = calls.lock().unwrap().clone();
        log
    }

    #[test]
    fn reregister_after_ip_change_requested() {
        let log = with_fake(FakeShim::default(), |e, _| {
            add(e);
            e.send(SipCommand::NetworkChanged);
        });
        assert_eq!(log, ["init", "add 9999", "reregister_all", "hangup_all", "remove 1", "destroy"]);
    }

    #[test]
    fn remove_unknown_account_is_noop() {
        let log = with_fake(FakeShim::default(), |e, rx| {
            e.send(SipCommand::RemoveAccount("nope".into()));
            assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "no event expected");
        });
        assert_eq!(log, ["init", "hangup_all", "destroy"]);
    }

    #[test]
    fn dial_input_strips_spaces_and_dots() {
        assert_eq!(normalize_dial("06 12.34.56.78"), "0612345678");
        assert_eq!(normalize_dial(" 9902 "), "9902");
    }

    #[test]
    fn make_call_builds_sip_uri() {
        assert_eq!(call_uri("9902", "198.51.100.250"), "sip:9902@198.51.100.250");
        assert_eq!(call_uri("06 12.34", "198.51.100.250"), "sip:061234@198.51.100.250");
        assert_eq!(call_uri("sip:201@other.example", "198.51.100.250"), "sip:201@other.example");
        let log = with_fake(FakeShim::default(), |e, rx| {
            e.send(SipCommand::AddAccount {
                key: "test".into(),
                cfg: AccountCfg { server: "198.51.100.250".into(), ..cfg() },
                password: "secret".into(),
            });
            e.send(SipCommand::MakeCall { key: "test".into(), uri: "99 02".into() });
            let ev = rx.recv_timeout(Duration::from_secs(2)).expect("an outgoing event");
            assert_eq!(
                ev,
                SipEvent::Outgoing {
                    key: "test".into(),
                    call: 1,
                    remote: "9902".into()
                }
            );
        });
        assert!(log.contains(&"make_call 1 sip:9902@198.51.100.250".to_string()), "{log:?}");
    }

    #[test]
    fn failed_call_is_reported() {
        with_fake(FakeShim::default(), |e, rx| {
            e.send(SipCommand::MakeCall { key: "nope".into(), uri: "9902".into() });
            let ev = rx.recv_timeout(Duration::from_secs(2)).expect("a failure event");
            assert_eq!(
                ev,
                SipEvent::CallFailed {
                    key: "nope".into(),
                    remote: "9902".into(),
                    code: 0
                }
            );
        });
    }

    #[test]
    fn second_incoming_answers_180_and_beeps() {
        let fake = FakeShim::default();
        let shim = fake.clone();
        let log = with_fake(fake, |e, _| {
            add(e);
            shim.emit(EV_INCOMING, 1, 0, 0);
            e.send(SipCommand::Answer(0));
            shim.emit(EV_CALL_STATE, 1, 0, 5);
            shim.emit(EV_INCOMING, 1, 1, 0);
        });
        assert_eq!(log, ["init", "add 9999", "answer 0 180", "answer 0 200", "answer 1 180", "beep", "hangup_all", "remove 1", "destroy"]);
    }

    #[test]
    fn hangup_declines_unanswered_incoming_else_bye() {
        let fake = FakeShim::default();
        let shim = fake.clone();
        let log = with_fake(fake, |e, _| {
            add(e);
            shim.emit(EV_INCOMING, 1, 0, 0);
            e.send(SipCommand::Hangup(0));
            shim.emit(EV_CALL_STATE, 1, 0, 6);
            shim.emit(EV_INCOMING, 1, 1, 0);
            e.send(SipCommand::Answer(1));
            e.send(SipCommand::Hangup(1));
        });
        assert_eq!(log, ["init", "add 9999", "answer 0 180", "answer 0 486", "answer 1 180", "answer 1 200", "hangup 1", "hangup_all", "remove 1", "destroy"]);
    }

    #[test]
    fn hold_error_reports_media_error() {
        let fake = FakeShim { hold_fails: Some(70013), ..Default::default() };
        with_fake(fake, |e, rx| {
            e.send(SipCommand::Hold(2, true));
            let ev = rx.recv_timeout(Duration::from_secs(2)).expect("a media error");
            assert_eq!(
                ev,
                SipEvent::MediaError {
                    call: 2,
                    text: "Mise en attente impossible".into()
                }
            );
        });
    }

    #[test]
    fn mute_reports_what_the_shim_applied() {
        with_fake(FakeShim::default(), |e, rx| {
            e.send(SipCommand::Mute(2, true));
            assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), SipEvent::Muted { call: 2, muted: true });
        });
        with_fake(FakeShim { mute_fails: Some(70013), ..Default::default() }, |e, rx| {
            e.send(SipCommand::Mute(2, false));
            assert_eq!(
                rx.recv_timeout(Duration::from_secs(2)).unwrap(),
                SipEvent::MediaError {
                    call: 2,
                    text: "Réactivation du micro impossible".into()
                }
            );
        });
    }

    #[test]
    fn held_media_status_is_reported() {
        let fake = FakeShim::default();
        let shim = fake.clone();
        with_fake(fake, |_, rx| {
            shim.emit(EV_HELD, 1, 3, 1);
            shim.emit(EV_HELD, 1, 3, 0);
            assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), SipEvent::Held { call: 3, held: true });
            assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), SipEvent::Held { call: 3, held: false });
        });
    }

    #[test]
    fn incoming_on_unknown_account_is_declined() {
        let fake = FakeShim::default();
        let shim = fake.clone();
        let log = with_fake(fake, |_, rx| {
            shim.emit(EV_INCOMING, 7, 0, 0);
            assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "no event expected");
        });
        assert_eq!(log, ["init", "answer 0 486", "hangup_all", "destroy"]);
    }

    #[test]
    fn hold_mute_dtmf_reach_the_shim() {
        let log = with_fake(FakeShim::default(), |e, _| {
            e.send(SipCommand::Hold(2, true));
            e.send(SipCommand::Mute(2, true));
            e.send(SipCommand::Dtmf(2, "12#".into()));
        });
        assert_eq!(log, ["init", "hold 2 true", "mute 2 true", "dtmf 2 12#", "hangup_all", "destroy"]);
    }

    #[test]
    fn noise_suppression_reaches_the_shim() {
        let log = with_fake(FakeShim::default(), |e, _| e.send(SipCommand::SetNoiseSuppression(false)));
        assert_eq!(log, ["init", "denoise false", "hangup_all", "destroy"]);
    }

    #[test]
    fn key_tones_reach_the_shim_for_keypad_keys_only() {
        let log = with_fake(FakeShim::default(), |e, _| {
            for digit in ['5', '*', '#', 'a', 'é'] {
                e.send(SipCommand::KeyTone(digit));
            }
        });
        assert_eq!(log, ["init", "key_tone 5", "key_tone *", "key_tone #", "hangup_all", "destroy"]);
    }

    fn add_on(engine: &SipEngine, server: &str) {
        engine.send(SipCommand::AddAccount {
            key: "test".into(),
            cfg: AccountCfg { server: server.into(), ..cfg() },
            password: "secret".into(),
        });
    }

    #[test]
    fn blind_transfer_sends_refer_to_uri() {
        let fake = FakeShim::default();
        let shim = fake.clone();
        let log = with_fake(fake, |e, rx| {
            add_on(e, "198.51.100.250");
            shim.emit(EV_INCOMING, 1, 0, 0);
            e.send(SipCommand::Answer(0));
            e.send(SipCommand::BlindTransfer(0, "99 03".into()));
            // Success: the transferor's leg is hung up.
            shim.emit_code(EV_TRANSFER, 1, 0, 200, 0);
            e.send(SipCommand::BlindTransfer(9, "9903".into()));
            let error = wait_for(rx, |ev| matches!(ev, SipEvent::MediaError { .. }));
            assert_eq!(error, SipEvent::MediaError { call: 9, text: "Transfert impossible".into() });
        });
        assert_eq!(log, ["init", "add 9999", "answer 0 180", "answer 0 200", "xfer 0 sip:9903@198.51.100.250", "hangup 0", "hangup_all", "remove 1", "destroy"]);
    }

    #[test]
    fn complete_attended_uses_replaces() {
        let fake = FakeShim::default();
        let shim = fake.clone();
        let log = with_fake(fake, |e, rx| {
            add_on(e, "198.51.100.250");
            e.send(SipCommand::MakeCall { key: "test".into(), uri: "9902".into() });
            e.send(SipCommand::Hold(1, true));
            e.send(SipCommand::MakeCall { key: "test".into(), uri: "9903".into() });
            e.send(SipCommand::CompleteAttended { held: 1, consult: 2 });
            shim.emit_code(EV_TRANSFER, 1, 1, 200, 0);
            let done = wait_for(rx, |ev| matches!(ev, SipEvent::Transfer { .. }));
            assert_eq!(done, SipEvent::Transfer { call: 1, code: 200 });
        });
        assert_eq!(
            log,
            [
                "init",
                "add 9999",
                "make_call 1 sip:9902@198.51.100.250",
                "hold 1 true",
                "make_call 1 sip:9903@198.51.100.250",
                "xfer_replaces 1 2",
                "hangup 1",
                "hangup 2",
                "hangup_all",
                "remove 1",
                "destroy"
            ]
        );
    }

    #[test]
    fn transfer_failure_keeps_call() {
        let fake = FakeShim::default();
        let shim = fake.clone();
        let mut state = crate::model::state::AppState::default();
        let log = with_fake(fake, |e, rx| {
            add_on(e, "198.51.100.250");
            e.send(SipCommand::MakeCall { key: "test".into(), uri: "9902".into() });
            e.send(SipCommand::BlindTransfer(1, "9903".into()));
            shim.emit_code(EV_TRANSFER, 1, 1, 486, 0);
            for _ in 0..2 {
                state.apply(&rx.recv_timeout(Duration::from_secs(2)).expect("an event"), 0);
            }
        });
        assert!(!log.contains(&"hangup 1".to_string()), "{log:?}");
        assert_eq!(state.calls.len(), 1);
        assert_eq!(state.calls[0].error.as_deref(), Some("Transfert refusé"));
    }

    fn watch(engine: &SipEngine, extensions: &[&str]) {
        engine.send(SipCommand::Watch {
            key: "test".into(),
            extensions: extensions.iter().map(|e| e.to_string()).collect(),
        });
    }

    #[test]
    fn watch_replaces_previous_list() {
        let log = with_fake(FakeShim::default(), |e, _| {
            add_on(e, "198.51.100.250");
            watch(e, &["9902", "9903"]);
            watch(e, &["9903"]);
        });
        assert_eq!(
            log,
            [
                "init",
                "add 9999",
                "watch 1 sip:9902@198.51.100.250",
                "presence 1 sip:9902@198.51.100.250",
                "watch 1 sip:9903@198.51.100.250",
                "presence 1 sip:9903@198.51.100.250",
                "unwatch 0",
                "unwatch 1",
                "hangup_all",
                "unwatch 2",
                "unwatch 3",
                "remove 1",
                "destroy"
            ]
        );
    }

    #[test]
    fn removing_account_drops_its_watches() {
        let log = with_fake(FakeShim::default(), |e, _| {
            add_on(e, "198.51.100.250");
            watch(e, &["9902"]);
            e.send(SipCommand::RemoveAccount("test".into()));
        });
        assert_eq!(
            log,
            ["init", "add 9999", "watch 1 sip:9902@198.51.100.250", "presence 1 sip:9902@198.51.100.250", "unwatch 0", "unwatch 1", "remove 1", "hangup_all", "destroy"]
        );
    }

    #[test]
    fn blf_notify_names_the_watched_extension() {
        let fake = FakeShim::default();
        let shim = fake.clone();
        with_fake(fake, |e, rx| {
            add_on(e, "198.51.100.250");
            watch(e, &["9902", "9903"]);
            // Buddy 2 is 9903's dialog watch (1 and 3 are presence); the body is forwarded untouched.
            shim.emit_blf(1, 2, "sip:9903@198.51.100.250", "<dialog-info/>");
            let ev = wait_for(rx, |ev| matches!(ev, SipEvent::BlfNotify { .. }));
            assert_eq!(
                ev,
                SipEvent::BlfNotify {
                    key: "test".into(),
                    extension: "9903".into(),
                    body: "<dialog-info/>".into()
                }
            );
            // An unknown buddy (already unwatched) is dropped, and so is a dialog NOTIFY on a presence buddy.
            shim.emit_blf(1, 7, "sip:9903@198.51.100.250", "");
            shim.emit_blf(1, 3, "sip:9903@198.51.100.250", "");
            assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "no event expected");
        });
    }

    #[test]
    fn presence_names_the_watched_extension() {
        let fake = FakeShim::default();
        let shim = fake.clone();
        with_fake(fake, |e, rx| {
            add_on(e, "198.51.100.250");
            watch(e, &["9902"]);
            // Buddy 1 is 9902's presence watch.
            for (state, online) in [(0, Some(false)), (1, Some(true)), (-1, None)] {
                shim.emit_presence(1, "sip:9902@198.51.100.250", state);
                let ev = wait_for(rx, |ev| matches!(ev, SipEvent::Presence { .. }));
                assert_eq!(
                    ev,
                    SipEvent::Presence {
                        key: "test".into(),
                        extension: "9902".into(),
                        online
                    }
                );
            }
            // The dialog buddy never reports presence.
            shim.emit_presence(0, "sip:9902@198.51.100.250", 0);
            assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "no event expected");
        });
    }

    #[test]
    fn blf_notify_with_stale_uri_is_dropped() {
        let fake = FakeShim::default();
        let shim = fake.clone();
        with_fake(fake, |e, rx| {
            add_on(e, "198.51.100.250");
            watch(e, &["9902"]);
            // Buddy 0 was reused for 9902: a NOTIFY queued for its previous URI must not be labeled 9902.
            shim.emit_blf(1, 0, "sip:9903@198.51.100.250", "<dialog-info/>");
            assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "no event expected");
        });
    }

    #[test]
    fn mwi_notify_names_the_account() {
        let fake = FakeShim::default();
        let shim = fake.clone();
        with_fake(fake, |e, rx| {
            add(e);
            shim.emit_mwi(1, "Messages-Waiting: yes\r\n");
            let ev = wait_for(rx, |ev| matches!(ev, SipEvent::Mwi { .. }));
            assert_eq!(
                ev,
                SipEvent::Mwi {
                    key: "test".into(),
                    body: "Messages-Waiting: yes\r\n".into()
                }
            );
            // No account behind the pjsua id (e.g. just removed): dropped.
            shim.emit_mwi(7, "Messages-Waiting: yes\r\n");
            assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "no event expected");
        });
    }

    #[test]
    fn pickup_dials_prefix_and_extension() {
        assert_eq!(pickup_uri("**", "9902", "198.51.100.250"), "sip:**9902@198.51.100.250");
    }

    /// Next event `f` accepts, skipping the others.
    fn wait_for(rx: &Receiver<SipEvent>, f: impl Fn(&SipEvent) -> bool) -> SipEvent {
        loop {
            let ev = rx.recv_timeout(Duration::from_secs(2)).expect("an event");
            if f(&ev) {
                return ev;
            }
        }
    }

    #[test]
    fn remove_account_reports_inactive() {
        with_fake(FakeShim::default(), |e, rx| {
            add(e);
            e.send(SipCommand::RemoveAccount("test".into()));
            let ev = rx.recv_timeout(Duration::from_secs(2)).expect("a registration event");
            assert_eq!(ev, SipEvent::Registration { key: "test".into(), code: 200, active: false });
        });
    }

    #[test]
    fn add_account_failure_is_reported_as_registration() {
        let fake = FakeShim { add_fails: Some(70004), ..Default::default() };
        with_fake(fake, |e, rx| {
            add(e);
            let ev = rx.recv_timeout(Duration::from_secs(2)).expect("a registration event");
            assert_eq!(ev, SipEvent::Registration { key: "test".into(), code: 0, active: false });
        });
    }

    #[test]
    fn shutdown_with_no_server_returns_quickly() {
        let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
        // A UDP socket that receives but never answers: the REGISTER it gets proves the account was added.
        let server = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        server.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let (tx, _rx) = channel();
        let engine = real_engine(tx);
        engine.send(SipCommand::AddAccount {
            key: "test".into(),
            cfg: AccountCfg {
                server: server.local_addr().unwrap().to_string(),
                ..cfg()
            },
            password: "secret".into(),
        });
        let mut buf = [0u8; 2048];
        let n = server.recv(&mut buf).expect("a REGISTER reaches the server");
        assert!(buf[..n].starts_with(b"REGISTER "), "got {:?}", String::from_utf8_lossy(&buf[..n.min(40)]));
        let started = Instant::now();
        engine.shutdown();
        assert!(started.elapsed() < Duration::from_secs(3), "shutdown took {:?}", started.elapsed());
    }
}
