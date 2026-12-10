//! Recording `Shim` for engine unit tests: no PJSIP, every call is appended to a shared log.
use super::engine::{BuddyId, Shim, ShimEvent};
use super::{AccId, AudioDevice, CallId};
use std::sync::{Arc, Mutex};

type Sink = Box<dyn Fn(ShimEvent) + Send>;

#[derive(Clone, Default)]
pub struct FakeShim {
    pub calls: Arc<Mutex<Vec<String>>>,
    /// When set, `add_account` fails with this pj status.
    pub add_fails: Option<i32>,
    /// When set, `hold` fails with this pj status.
    pub hold_fails: Option<i32>,
    /// When set, `mute` fails with this pj status.
    pub mute_fails: Option<i32>,
    pub next_acc: AccId,
    pub next_call: CallId,
    pub next_buddy: BuddyId,
    /// The engine's event sink, so a test can inject shim events.
    pub sink: Arc<Mutex<Option<Sink>>>,
}

impl FakeShim {
    fn log(&self, s: impl Into<String>) {
        self.calls.lock().unwrap().push(s.into());
    }

    /// Delivers an event as if PJSIP had raised it.
    pub fn emit(&self, kind: i32, acc: AccId, call: CallId, state: i32) {
        self.emit_code(kind, acc, call, 0, state);
    }

    /// Same as `emit`, with a status code (SIP code of a call state or transfer status).
    pub fn emit_code(&self, kind: i32, acc: AccId, call: CallId, code: i32, state: i32) {
        let ev = ShimEvent {
            kind,
            acc,
            call,
            code,
            state,
            text: String::new(),
            remote: "201".into(),
        };
        (self.sink.lock().unwrap().as_ref().expect("engine started"))(ev);
    }

    /// A NOTIFY body received on `buddy`'s dialog-event subscription to `uri`.
    pub fn emit_blf(&self, acc: AccId, buddy: BuddyId, uri: &str, body: &str) {
        self.emit_text(6, acc, buddy, body, uri);
    }
    pub fn emit_presence(&self, buddy: BuddyId, uri: &str, state: i32) {
        let ev = ShimEvent {
            kind: 9,
            acc: -1,
            call: buddy,
            code: 0,
            state,
            text: String::new(),
            remote: uri.into(),
        };
        (self.sink.lock().unwrap().as_ref().expect("engine started"))(ev);
    }

    /// A message-summary NOTIFY body received for account `acc`.
    pub fn emit_mwi(&self, acc: AccId, body: &str) {
        self.emit_text(8, acc, -1, body, "");
    }

    fn emit_text(&self, kind: i32, acc: AccId, call: CallId, text: &str, remote: &str) {
        let ev = ShimEvent {
            kind,
            acc,
            call,
            code: 0,
            state: 0,
            text: text.into(),
            remote: remote.into(),
        };
        (self.sink.lock().unwrap().as_ref().expect("engine started"))(ev);
    }
}

impl Shim for FakeShim {
    fn init(&mut self, _port: u16, sink: Sink) -> Result<(), i32> {
        *self.sink.lock().unwrap() = Some(sink);
        self.log("init");
        Ok(())
    }
    fn destroy(&mut self) {
        self.log("destroy");
    }
    fn add_account(&mut self, _display: &str, user: &str, _auth_user: Option<&str>, _password: &str, _server: &str) -> Result<AccId, i32> {
        self.log(format!("add {user}"));
        if let Some(st) = self.add_fails {
            return Err(st);
        }
        self.next_acc += 1;
        Ok(self.next_acc)
    }
    fn remove_account(&mut self, acc: AccId) -> Result<(), i32> {
        self.log(format!("remove {acc}"));
        Ok(())
    }
    fn reregister_all(&mut self) -> Result<(), i32> {
        self.log("reregister_all");
        Ok(())
    }
    fn hangup_all(&mut self) {
        self.log("hangup_all");
    }
    fn call_count(&self) -> usize {
        0
    }
    fn audio_devices(&self) -> Vec<AudioDevice> {
        vec![]
    }
    fn set_audio_devs(&mut self, _capture: i32, _playback: i32) -> Result<(), i32> {
        Ok(())
    }
    fn set_levels(&mut self, capture: f32, playback: f32) -> Result<(), i32> {
        self.log(format!("levels {capture} {playback}"));
        Ok(())
    }
    fn set_denoise(&mut self, on: bool) -> Result<(), i32> {
        self.log(format!("denoise {on}"));
        Ok(())
    }
    fn make_call(&mut self, acc: AccId, uri: &str) -> Result<CallId, i32> {
        self.log(format!("make_call {acc} {uri}"));
        self.next_call += 1;
        Ok(self.next_call)
    }
    fn answer(&mut self, call: CallId, code: u16) -> Result<(), i32> {
        self.log(format!("answer {call} {code}"));
        Ok(())
    }
    fn hangup(&mut self, call: CallId) -> Result<(), i32> {
        self.log(format!("hangup {call}"));
        Ok(())
    }
    fn hold(&mut self, call: CallId, on: bool) -> Result<(), i32> {
        self.log(format!("hold {call} {on}"));
        self.hold_fails.map_or(Ok(()), Err)
    }
    fn mute(&mut self, call: CallId, on: bool) -> Result<(), i32> {
        self.log(format!("mute {call} {on}"));
        self.mute_fails.map_or(Ok(()), Err)
    }
    fn dtmf(&mut self, call: CallId, digits: &str) -> Result<(), i32> {
        self.log(format!("dtmf {call} {digits}"));
        Ok(())
    }
    fn play_waiting_beep(&mut self) -> Result<(), i32> {
        self.log("beep");
        Ok(())
    }
    fn play_key_tone(&mut self, digit: char) -> Result<(), i32> {
        self.log(format!("key_tone {digit}"));
        Ok(())
    }
    fn xfer(&mut self, call: CallId, uri: &str) -> Result<(), i32> {
        self.log(format!("xfer {call} {uri}"));
        Ok(())
    }
    fn xfer_replaces(&mut self, call: CallId, dest: CallId) -> Result<(), i32> {
        self.log(format!("xfer_replaces {call} {dest}"));
        Ok(())
    }
    fn watch(&mut self, acc: AccId, uri: &str, presence: bool) -> Result<BuddyId, i32> {
        self.log(format!("{} {acc} {uri}", if presence { "presence" } else { "watch" }));
        self.next_buddy += 1;
        Ok(self.next_buddy - 1)
    }
    fn unwatch(&mut self, buddy: BuddyId) -> Result<(), i32> {
        self.log(format!("unwatch {buddy}"));
        Ok(())
    }
}
