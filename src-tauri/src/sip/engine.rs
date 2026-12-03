use super::ffi::PjShim;
use super::{AccId, AudioDevice, CallPhase, SipCommand, SipEvent};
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
    pub ext: String,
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
    fn ring(&mut self, on: bool) -> Result<(), i32>;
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
                Engine { shim, events, accounts: HashMap::new() }.run(rx);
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
    /// Persistent account key -> pjsua account id.
    accounts: HashMap<String, AccId>,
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
                        self.accounts.insert(key, acc);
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
            SipCommand::Ring(on) => {
                if let Err(st) = self.shim.ring(on) {
                    eprintln!("sip: ring failed (status {st})");
                }
            }
            SipCommand::NetworkChanged => {
                if let Err(st) = self.shim.reregister_all() {
                    eprintln!("sip: re-register failed (status {st})");
                }
            }
            SipCommand::Shutdown => {}
            // Calls, transfers and BLF arrive in later tasks.
            _ => eprintln!("sip: command not supported yet"),
        }
    }

    fn remove(&mut self, key: &str) {
        if let Some(acc) = self.accounts.remove(key) {
            let _ = self.shim.remove_account(acc);
            // pjsua's own un-REGISTER report would find no key any more, so say it here (200 + inactive = "Off" in model::state).
            let _ = self.events.send(SipEvent::Registration { key: key.into(), code: 200, active: false });
        }
    }

    fn key_of(&self, acc: AccId) -> Option<String> {
        self.accounts.iter().find(|(_, &a)| a == acc).map(|(k, _)| k.clone())
    }

    fn event(&mut self, ev: ShimEvent) {
        let code = u16::try_from(ev.code).unwrap_or(0);
        let event = match ev.kind {
            EV_REG => self.key_of(ev.acc).map(|key| SipEvent::Registration { key, code, active: ev.state != 0 }),
            EV_INCOMING => self.key_of(ev.acc).map(|key| SipEvent::Incoming { key, call: ev.call, remote: ev.remote }),
            EV_CALL_STATE => call_phase(ev.state).map(|state| SipEvent::CallState { call: ev.call, state, code }),
            EV_MEDIA_ERROR => Some(SipEvent::MediaError { call: ev.call, text: ev.text }),
            EV_TRANSFER => Some(SipEvent::Transfer { call: ev.call, code }),
            EV_BLF => self.key_of(ev.acc).map(|key| SipEvent::BlfNotify { key, extension: ev.ext, body: ev.text }),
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
        // Sends the un-REGISTERs without waiting; destroy then skips the network entirely.
        for (_, acc) in self.accounts.drain() {
            let _ = self.shim.remove_account(acc);
        }
        self.shim.destroy();
    }
}

// vox_event kinds, see pjsip/vox.h.
const EV_REG: i32 = 1;
const EV_INCOMING: i32 = 2;
const EV_CALL_STATE: i32 = 3;
const EV_MEDIA_ERROR: i32 = 4;
const EV_TRANSFER: i32 = 5;
const EV_BLF: i32 = 6;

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

    #[test]
    fn starts_and_shuts_down_without_accounts() {
        let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
        let (tx, _rx) = channel();
        let engine = SipEngine::start(0, tx).expect("engine starts");
        engine.shutdown();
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
        let log = with_fake(FakeShim::default(), |e, _| e.send(SipCommand::RemoveAccount("nope".into())));
        assert_eq!(log, ["init", "hangup_all", "destroy"]);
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
        let engine = SipEngine::start(0, tx).expect("engine starts");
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
