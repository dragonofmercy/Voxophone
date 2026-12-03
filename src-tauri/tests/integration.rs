//! Live SIP tests against the test server. All `#[ignore]`: run with the env file loaded and one thread, e.g.
//! `set -a; . keys/test-extensions.env; set +a; cargo test --test integration -- --ignored`
//! Only the dedicated test extensions (VOX_TEST_*) may be used. The Mutex serializes tests: pjsua is a process singleton.
use std::sync::mpsc::{channel, Receiver};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use voxophone_lib::sip::{AccountCfg, SipCommand, SipEngine, SipEvent};

static PJSUA: Mutex<()> = Mutex::new(());

fn var(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set: load keys/test-extensions.env before running"))
}

fn cfg() -> AccountCfg {
    let ext = var("VOX_TEST_EXT_A");
    AccountCfg {
        display_name: "Test A".into(),
        extension: ext,
        auth_user: None,
        server: var("VOX_TEST_SERVER"),
    }
}

/// Waits for the next registration event of "a" (events of other kinds are skipped).
fn registration(rx: &Receiver<SipEvent>, within: Duration) -> (u16, bool) {
    let end = Instant::now() + within;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(SipEvent::Registration { key, code, active }) if key == "a" => return (code, active),
            Ok(e) => eprintln!("skipped {e:?}"),
            Err(_) => panic!("no registration event within {within:?}"),
        }
    }
}

#[test]
#[ignore]
fn registers_test_extension() {
    let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
    let (tx, rx) = channel();
    let engine = SipEngine::start(0, tx).expect("engine starts");
    engine.send(SipCommand::AddAccount {
        key: "a".into(),
        cfg: cfg(),
        password: var("VOX_TEST_PASS_A"),
    });
    assert_eq!(registration(&rx, Duration::from_secs(5)), (200, true));
    engine.send(SipCommand::RemoveAccount("a".into()));
    // Removing the account sends an un-REGISTER; pjsua reports it as inactive.
    let (_, active) = registration(&rx, Duration::from_secs(5));
    assert!(!active);
    engine.shutdown();
}

#[test]
#[ignore]
fn wrong_password_reports_401_or_403() {
    let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
    let (tx, rx) = channel();
    let engine = SipEngine::start(0, tx).expect("engine starts");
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
