//! Live SIP tests against the test server. All `#[ignore]`: run with the env file loaded and one thread, e.g.
//! `set -a; . keys/test-extensions.env; VOX_NULL_AUDIO=1; set +a; cargo test --test integration -- --ignored --test-threads=1`
//! Only the dedicated test extensions 9901-9903 may be used (asserted when loaded). The Mutex serializes tests: pjsua is a process singleton.
//! Calls run between two accounts (A and B) of the same engine: pjsua routes the INVITE for B to account B. No sound card (VOX_NULL_AUDIO).
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use voxophone_lib::sip::{AccountCfg, CallId, CallPhase, SipCommand, SipEngine, SipEvent};

static PJSUA: Mutex<()> = Mutex::new(());

fn var(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set: load keys/test-extensions.env before running"))
}

/// A test extension; anything outside 9901-9903 would reach real users of the production server.
fn ext(name: &str) -> String {
    let ext = var(name);
    assert!(["9901", "9902", "9903"].contains(&ext.as_str()), "{name} must be a test extension (9901-9903)");
    ext
}

fn cfg() -> AccountCfg {
    AccountCfg {
        display_name: "Test A".into(),
        extension: ext("VOX_TEST_EXT_A"),
        auth_user: None,
        server: var("VOX_TEST_SERVER"),
    }
}

fn start(tx: Sender<SipEvent>) -> SipEngine {
    std::env::set_var("VOX_NULL_AUDIO", "1");
    SipEngine::start(0, tx).expect("engine starts")
}

/// Waits for the first event `f` accepts (others are skipped).
fn wait<T>(rx: &Receiver<SipEvent>, within: Duration, what: &str, mut f: impl FnMut(&SipEvent) -> Option<T>) -> T {
    let end = Instant::now() + within;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(e) => match f(&e) {
                Some(v) => return v,
                None => eprintln!("skipped {e:?}"),
            },
            Err(_) => panic!("no {what} within {within:?}"),
        }
    }
}

/// Waits for the next registration event of `key`.
fn registration_of(rx: &Receiver<SipEvent>, key: &str, within: Duration) -> (u16, bool) {
    wait(rx, within, "registration event", |e| match e {
        SipEvent::Registration { key: k, code, active } if k == key => Some((*code, *active)),
        _ => None,
    })
}

fn registration(rx: &Receiver<SipEvent>, within: Duration) -> (u16, bool) {
    registration_of(rx, "a", within)
}

/// Waits until every call of `calls` has reached `phase`. Any other end of call fails the test.
fn reach(rx: &Receiver<SipEvent>, calls: &[CallId], phase: CallPhase) {
    let mut left: Vec<CallId> = calls.to_vec();
    while !left.is_empty() {
        let call = wait(rx, Duration::from_secs(10), &format!("{phase:?} for {left:?}"), |e| match e {
            SipEvent::CallState { call, state, .. } if *state == phase && left.contains(call) => Some(*call),
            SipEvent::CallState { call, state: CallPhase::Disconnected, code } => panic!("call {call} ended early ({code})"),
            SipEvent::MediaError { call, text } => panic!("media error on call {call}: {text}"),
            _ => None,
        });
        left.retain(|c| *c != call);
    }
}

/// Registers A and B in one engine, A calls B, B answers: returns (engine, events, A's call, B's call), both Confirmed.
fn connected() -> (SipEngine, Receiver<SipEvent>, CallId, CallId) {
    let (tx, rx) = channel();
    let engine = start(tx);
    let server = var("VOX_TEST_SERVER");
    let b_ext = ext("VOX_TEST_EXT_B");
    engine.send(SipCommand::AddAccount {
        key: "a".into(),
        cfg: cfg(),
        password: var("VOX_TEST_PASS_A"),
    });
    engine.send(SipCommand::AddAccount {
        key: "b".into(),
        cfg: AccountCfg {
            display_name: "Test B".into(),
            extension: b_ext.clone(),
            auth_user: None,
            server,
        },
        password: var("VOX_TEST_PASS_B"),
    });
    // A and B register in any order.
    let mut left = vec!["a", "b"];
    while !left.is_empty() {
        let key = wait(&rx, Duration::from_secs(5), "registration of a and b", |e| match e {
            SipEvent::Registration { key, code: 200, active: true } => Some(key.clone()),
            SipEvent::Registration { key, code, .. } => panic!("{key} failed to register ({code})"),
            _ => None,
        });
        left.retain(|k| *k != key);
    }
    engine.send(SipCommand::MakeCall { key: "a".into(), uri: b_ext.clone() });
    let a_call = wait(&rx, Duration::from_secs(5), "outgoing event", |e| match e {
        SipEvent::Outgoing { key, call, remote } if key == "a" => {
            assert_eq!(*remote, b_ext);
            Some(*call)
        }
        SipEvent::CallFailed { code, .. } => panic!("call failed ({code})"),
        _ => None,
    });
    let b_call = wait(&rx, Duration::from_secs(10), "incoming event on b", |e| match e {
        SipEvent::Incoming { key, call, .. } if key == "b" => Some(*call),
        _ => None,
    });
    engine.send(SipCommand::Answer(b_call));
    reach(&rx, &[a_call, b_call], CallPhase::Confirmed);
    (engine, rx, a_call, b_call)
}

/// Fails if either call ends or reports a media error within `d`.
fn stays_up(rx: &Receiver<SipEvent>, d: Duration) {
    let end = Instant::now() + d;
    while let Ok(e) = rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
        assert!(!matches!(e, SipEvent::CallState { state: CallPhase::Disconnected, .. } | SipEvent::MediaError { .. }), "unexpected {e:?}");
    }
}

/// Waits for the real hold state of `call` (from its media status) to become `want`.
fn held(rx: &Receiver<SipEvent>, call: CallId, want: bool) {
    wait(rx, Duration::from_secs(5), &format!("Held {want} on call {call}"), |e| match e {
        SipEvent::Held { call: c, held } if *c == call && *held == want => Some(()),
        SipEvent::CallState { call, state: CallPhase::Disconnected, code } => panic!("call {call} ended early ({code})"),
        SipEvent::MediaError { call, text } => panic!("media error on call {call}: {text}"),
        _ => None,
    })
}

fn hang_up(engine: SipEngine, rx: &Receiver<SipEvent>, a_call: CallId, b_call: CallId) {
    engine.send(SipCommand::Hangup(a_call));
    reach(rx, &[a_call, b_call], CallPhase::Disconnected);
    engine.shutdown();
}

#[test]
#[ignore]
fn registers_test_extension() {
    let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
    let (tx, rx) = channel();
    let engine = start(tx);
    engine.send(SipCommand::AddAccount {
        key: "a".into(),
        cfg: cfg(),
        password: var("VOX_TEST_PASS_A"),
    });
    assert_eq!(registration(&rx, Duration::from_secs(5)), (200, true));
    engine.send(SipCommand::RemoveAccount("a".into()));
    // The engine itself reports a removed account as inactive (pjsua's un-REGISTER report no longer maps to a key).
    let (_, active) = registration(&rx, Duration::from_secs(5));
    assert!(!active);
    engine.shutdown();
}

#[test]
#[ignore]
fn wrong_password_reports_401_or_403() {
    let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
    let (tx, rx) = channel();
    let engine = start(tx);
    engine.send(SipCommand::AddAccount {
        key: "a".into(),
        cfg: cfg(),
        password: "definitely-wrong-password".into(),
    });
    let (code, active) = registration(&rx, Duration::from_secs(10));
    assert!(matches!(code, 401 | 403), "got {code}");
    assert!(!active);
    engine.shutdown();
}

#[test]
#[ignore]
fn a_calls_b_and_hangs_up() {
    let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
    let (engine, rx, a_call, b_call) = connected();
    hang_up(engine, &rx, a_call, b_call);
}

#[test]
#[ignore]
fn hold_and_resume() {
    let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
    let (engine, rx, a_call, b_call) = connected();
    // Asterisk may re-INVITE right after the answer; pjsua refuses a hold (PJ_EINVALIDOP) while that is pending.
    stays_up(&rx, Duration::from_secs(1));
    engine.send(SipCommand::Hold(a_call, true));
    held(&rx, a_call, true);
    engine.send(SipCommand::Hold(a_call, false));
    held(&rx, a_call, false);
    hang_up(engine, &rx, a_call, b_call);
}

#[test]
#[ignore]
fn dtmf_does_not_fail() {
    let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
    let (engine, rx, a_call, b_call) = connected();
    engine.send(SipCommand::Dtmf(a_call, "123#".into()));
    engine.send(SipCommand::Mute(a_call, true));
    stays_up(&rx, Duration::from_secs(2));
    engine.send(SipCommand::Mute(a_call, false));
    hang_up(engine, &rx, a_call, b_call);
}
