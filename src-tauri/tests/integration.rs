//! Live SIP tests against the test server. All `#[ignore]`: run with the env file loaded and one thread, e.g.
//! `set -a; . keys/test-extensions.env; VOX_NULL_AUDIO=1; set +a; cargo test --test integration -- --ignored --test-threads=1`
//! Only the dedicated test extensions 9901-9903 may be used (asserted when loaded). The Mutex serializes tests: pjsua is a process singleton.
//! Calls run between accounts (A, B and, for transfers, C) of the same engine: pjsua routes the INVITE for B to account B. No sound card (VOX_NULL_AUDIO).
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use voxophone_lib::model::blf::{parse_dialog_info, BlfState};
use voxophone_lib::model::mwi::parse_message_summary;
use voxophone_lib::sip::{pickup_uri, AccountCfg, CallId, CallPhase, SipCommand, SipEngine, SipEvent};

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

/// Adds account `key` ("a", "b" or "c") from VOX_TEST_EXT_<KEY> and VOX_TEST_PASS_<KEY>.
fn add_account(engine: &SipEngine, key: &str) {
    let up = key.to_uppercase();
    engine.send(SipCommand::AddAccount {
        key: key.into(),
        cfg: AccountCfg {
            display_name: format!("Test {up}"),
            extension: ext(&format!("VOX_TEST_EXT_{up}")),
            auth_user: None,
            server: var("VOX_TEST_SERVER"),
        },
        password: var(&format!("VOX_TEST_PASS_{up}")),
    });
}

/// Registers `keys` in a fresh engine.
fn registered(keys: &[&str]) -> (SipEngine, Receiver<SipEvent>) {
    let (tx, rx) = channel();
    let engine = start(tx);
    for key in keys {
        add_account(&engine, key);
    }
    // Accounts register in any order.
    let mut left = keys.to_vec();
    while !left.is_empty() {
        let key = wait(&rx, Duration::from_secs(5), "registration of every account", |e| match e {
            SipEvent::Registration { key, code: 200, active: true } => Some(key.clone()),
            SipEvent::Registration { key, code, .. } => panic!("{key} failed to register ({code})"),
            _ => None,
        });
        left.retain(|k| *k != key);
    }
    (engine, rx)
}

/// Registers `keys` (at least "a" and "b") in one engine, A calls B, B answers: returns (engine, events, A's call, B's call), both Confirmed.
fn connected(keys: &[&str]) -> (SipEngine, Receiver<SipEvent>, CallId, CallId) {
    let (engine, rx) = registered(keys);
    let b_ext = ext("VOX_TEST_EXT_B");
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
    let (engine, rx, a_call, b_call) = connected(&["a", "b"]);
    hang_up(engine, &rx, a_call, b_call);
}

#[test]
#[ignore]
fn hold_and_resume() {
    let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
    let (engine, rx, a_call, b_call) = connected(&["a", "b"]);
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
    let (engine, rx, a_call, b_call) = connected(&["a", "b"]);
    engine.send(SipCommand::Dtmf(a_call, "123#".into()));
    engine.send(SipCommand::Mute(a_call, true));
    stays_up(&rx, Duration::from_secs(2));
    engine.send(SipCommand::Mute(a_call, false));
    hang_up(engine, &rx, a_call, b_call);
}

/// Waits until every transferor leg of `gone` has ended; with `answer_c`, also answers the transferred call ringing on C and waits for it to be Confirmed.
/// Any other end of call, media error or refused transfer fails the test. Returns C's new call, if any.
fn transferred(engine: &SipEngine, rx: &Receiver<SipEvent>, gone: &[CallId], answer_c: bool) -> Option<CallId> {
    let a_ext = ext("VOX_TEST_EXT_A");
    let mut left = gone.to_vec();
    let (mut c_call, mut c_up) = (None, !answer_c);
    let end = Instant::now() + Duration::from_secs(15);
    while !(c_up && left.is_empty()) {
        let e = rx
            .recv_timeout(end.saturating_duration_since(Instant::now()))
            .unwrap_or_else(|_| panic!("transfer incomplete: C call {c_call:?} confirmed {c_up}, transferor legs still up {left:?}"));
        eprintln!("transfer: {e:?}");
        match &e {
            SipEvent::Incoming { key, call, remote } if key == "c" && answer_c && c_call.is_none() => {
                assert!(remote.contains(&a_ext), "C sees {remote}, expected A ({a_ext})");
                engine.send(SipCommand::Answer(*call));
                c_call = Some(*call);
            }
            SipEvent::CallState { call, state: CallPhase::Confirmed, .. } if Some(*call) == c_call => c_up = true,
            SipEvent::CallState { call, state: CallPhase::Disconnected, code } => {
                assert!(left.contains(call), "call {call} ended ({code})");
                left.retain(|c| c != call);
            }
            SipEvent::Transfer { code, .. } => assert!((200..300).contains(code), "transfer refused ({code})"),
            SipEvent::MediaError { call, text } => panic!("media error on call {call}: {text}"),
            _ => {}
        }
    }
    c_call
}

#[test]
#[ignore]
fn blind_transfer_a_to_c() {
    let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
    let (engine, rx, a_call, b_call) = connected(&["a", "b", "c"]);
    stays_up(&rx, Duration::from_secs(1));
    engine.send(SipCommand::BlindTransfer(b_call, ext("VOX_TEST_EXT_C")));
    let c_call = transferred(&engine, &rx, &[b_call], true).expect("C got a call");
    // A and C talk to each other: they stay up, and A hanging up ends C's call.
    stays_up(&rx, Duration::from_secs(2));
    hang_up(engine, &rx, a_call, c_call);
}

#[test]
#[ignore]
fn attended_transfer_a_to_c() {
    let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
    let (engine, rx, a_call, b_call) = connected(&["a", "b", "c"]);
    let c_ext = ext("VOX_TEST_EXT_C");
    stays_up(&rx, Duration::from_secs(1));
    engine.send(SipCommand::Hold(b_call, true));
    held(&rx, b_call, true);
    engine.send(SipCommand::MakeCall { key: "b".into(), uri: c_ext.clone() });
    let consult = wait(&rx, Duration::from_secs(5), "consult call", |e| match e {
        SipEvent::Outgoing { key, call, .. } if key == "b" => Some(*call),
        SipEvent::CallFailed { code, .. } => panic!("consult call failed ({code})"),
        _ => None,
    });
    let c_call = wait(&rx, Duration::from_secs(10), "incoming event on c", |e| match e {
        SipEvent::Incoming { key, call, .. } if key == "c" => Some(*call),
        _ => None,
    });
    engine.send(SipCommand::Answer(c_call));
    reach(&rx, &[consult, c_call], CallPhase::Confirmed);
    stays_up(&rx, Duration::from_secs(1));
    engine.send(SipCommand::CompleteAttended { held: b_call, consult });
    transferred(&engine, &rx, &[b_call, consult], false);
    stays_up(&rx, Duration::from_secs(2));
    hang_up(engine, &rx, a_call, c_call);
}

/// A holds B and consults C, C hangs up: the microphone path of the held call must survive the consult's end (the shim
/// drops the denoiser input only once no call is left), so resuming B brings its media back without error.
#[test]
#[ignore]
fn consult_hangup_keeps_first_call_audio() {
    let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
    let (engine, rx, a_call, b_call) = connected(&["a", "b", "c"]);
    stays_up(&rx, Duration::from_secs(1));
    engine.send(SipCommand::Hold(a_call, true));
    held(&rx, a_call, true);
    engine.send(SipCommand::MakeCall { key: "a".into(), uri: ext("VOX_TEST_EXT_C") });
    let consult = outgoing(&rx, "a");
    let c_call = wait(&rx, Duration::from_secs(10), "incoming event on c", |e| match e {
        SipEvent::Incoming { key, call, .. } if key == "c" => Some(*call),
        _ => None,
    });
    engine.send(SipCommand::Answer(c_call));
    reach(&rx, &[consult, c_call], CallPhase::Confirmed);
    stays_up(&rx, Duration::from_secs(1));
    engine.send(SipCommand::Hangup(c_call));
    reach(&rx, &[consult, c_call], CallPhase::Disconnected);
    engine.send(SipCommand::Hold(a_call, false));
    held(&rx, a_call, false);
    stays_up(&rx, Duration::from_secs(1));
    hang_up(engine, &rx, a_call, b_call);
}

/// Muting before the media exists, then unmuting once the call is up, connects the microphone path without error.
#[test]
#[ignore]
fn mute_before_media_then_unmute() {
    let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
    let (engine, rx) = registered(&["a", "b"]);
    engine.send(SipCommand::MakeCall { key: "a".into(), uri: ext("VOX_TEST_EXT_B") });
    let a_call = outgoing(&rx, "a");
    engine.send(SipCommand::Mute(a_call, true));
    let (mut b_call, mut muted) = (None, false);
    while b_call.is_none() || !muted {
        match wait(&rx, Duration::from_secs(10), "Muted and incoming event on b", |e| matches!(e, SipEvent::Incoming { .. } | SipEvent::Muted { .. }).then(|| e.clone())) {
            SipEvent::Incoming { key, call, .. } if key == "b" => b_call = Some(call),
            SipEvent::Muted { call, muted: m } => {
                assert_eq!((call, m), (a_call, true));
                muted = true;
            }
            _ => {}
        }
    }
    let b_call = b_call.expect("B rings");
    engine.send(SipCommand::Answer(b_call));
    reach(&rx, &[a_call, b_call], CallPhase::Confirmed);
    stays_up(&rx, Duration::from_secs(1));
    engine.send(SipCommand::Mute(a_call, false));
    wait(&rx, Duration::from_secs(5), "Muted false", |e| match e {
        SipEvent::Muted { call, muted: false } if *call == a_call => Some(()),
        SipEvent::Muted { call, muted: true } => panic!("call {call} still muted"),
        SipEvent::MediaError { call, text } => panic!("media error on call {call}: {text}"),
        _ => None,
    });
    hang_up(engine, &rx, a_call, b_call);
}

/// Call id of the next call placed by account `key`.
fn outgoing(rx: &Receiver<SipEvent>, key: &str) -> CallId {
    wait(rx, Duration::from_secs(5), &format!("outgoing call of {key}"), |e| match e {
        SipEvent::Outgoing { key: k, call, .. } if k == key => Some(*call),
        SipEvent::CallFailed { code, .. } => panic!("call failed ({code})"),
        _ => None,
    })
}

/// Waits until A's lamp for `ext` reaches `want`; returns the NOTIFY body.
fn blf(rx: &Receiver<SipEvent>, ext: &str, want: BlfState) -> String {
    wait(rx, Duration::from_secs(10), &format!("BLF {want:?} for {ext}"), |e| match e {
        SipEvent::BlfNotify { key, extension, body } if key == "a" && extension == ext && parse_dialog_info(body) == want => Some(body.clone()),
        _ => None,
    })
}

/// C calls B (ringing, never answered) while A watches B: returns (C's call, B's call).
fn c_rings_b(engine: &SipEngine, rx: &Receiver<SipEvent>, b_ext: &str) -> (CallId, CallId) {
    engine.send(SipCommand::Watch { key: "a".into(), extensions: vec![b_ext.into()] });
    eprintln!("BLF idle body:\n{}", blf(rx, b_ext, BlfState::Idle));
    engine.send(SipCommand::MakeCall { key: "c".into(), uri: b_ext.into() });
    let c_call = outgoing(rx, "c");
    let b_call = wait(rx, Duration::from_secs(10), "incoming event on b", |e| match e {
        SipEvent::Incoming { key, call, .. } if key == "b" => Some(*call),
        _ => None,
    });
    eprintln!("BLF ringing body:\n{}", blf(rx, b_ext, BlfState::Ringing));
    (c_call, b_call)
}

#[test]
#[ignore]
fn blf_sees_ringing_then_idle() {
    let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
    let (engine, rx) = registered(&["a", "b", "c"]);
    let b_ext = ext("VOX_TEST_EXT_B");
    let (c_call, b_call) = c_rings_b(&engine, &rx, &b_ext);
    engine.send(SipCommand::Hangup(c_call));
    reach(&rx, &[c_call, b_call], CallPhase::Disconnected);
    eprintln!("BLF idle again body:\n{}", blf(&rx, &b_ext, BlfState::Idle));
    engine.send(SipCommand::Watch { key: "a".into(), extensions: vec![] });
    engine.shutdown();
}

/// B declines C's call (the Rejeter button): C must end with a code that plays the busy sound (model::state, Effect::Busy),
/// and B's own leg with 486, which plays the hang-up sound (a caller giving up is 487, silent).
#[test]
#[ignore]
fn declined_call_ends_with_busy_code() {
    let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
    let (engine, rx) = registered(&["a", "b", "c"]);
    let (c_call, b_call) = c_rings_b(&engine, &rx, &ext("VOX_TEST_EXT_B"));
    engine.send(SipCommand::Hangup(b_call));
    let (mut b_code, mut c_code) = (None, None);
    let (b_code, code) = wait(&rx, Duration::from_secs(10), "both legs to end", |e| {
        if let SipEvent::CallState { call, state: CallPhase::Disconnected, code } = e {
            if *call == b_call {
                b_code = Some(*code);
            } else if *call == c_call {
                c_code = Some(*code);
            }
        }
        b_code.zip(c_code)
    });
    eprintln!("declined call ended with {code}, its own leg with {b_code}");
    assert_eq!(b_code, 486);
    assert!(matches!(code, 486 | 600 | 603), "got {code}");
    engine.send(SipCommand::Watch { key: "a".into(), extensions: vec![] });
    engine.shutdown();
}

/// Documents what Asterisk 13 sends for an unregistered extension (C is not registered here): the dialog-info carries no
/// distinct "unavailable" state, so the lamp shows idle (see README, BLF colours).
#[test]
#[ignore]
fn blf_of_unregistered_extension_is_idle() {
    let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
    let (engine, rx) = registered(&["a"]);
    let c_ext = ext("VOX_TEST_EXT_C");
    engine.send(SipCommand::Watch {
        key: "a".into(),
        extensions: vec![c_ext.clone()],
    });
    let body = wait(&rx, Duration::from_secs(10), &format!("BLF NOTIFY for {c_ext}"), |e| match e {
        SipEvent::BlfNotify { key, extension, body } if key == "a" && *extension == c_ext => Some(body.clone()),
        _ => None,
    });
    eprintln!("BLF body for unregistered {c_ext}:\n{body}");
    assert_eq!(parse_dialog_info(&body), BlfState::Idle);
    engine.send(SipCommand::Watch { key: "a".into(), extensions: vec![] });
    engine.shutdown();
}

/// What the dialog package cannot tell: presence is open for a registered extension (B), closed for an unregistered one (C).
/// Run it alone (`cargo test --test integration presence -- --ignored`): after the transfer tests, C's registration can
/// outlive their shutdown on the server for a few minutes, so C still shows open.
#[test]
#[ignore]
fn presence_tells_registered_from_unregistered() {
    let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
    let (engine, rx) = registered(&["a", "b"]);
    let (b_ext, c_ext) = (ext("VOX_TEST_EXT_B"), ext("VOX_TEST_EXT_C"));
    engine.send(SipCommand::Watch {
        key: "a".into(),
        extensions: vec![b_ext.clone(), c_ext.clone()],
    });
    let (mut b, mut c) = (None, None);
    // Asterisk may first report B closed until its qualify OPTIONS is answered: keep the latest of each.
    wait(&rx, Duration::from_secs(20), "presence open for B and closed for C", |e| {
        if let SipEvent::Presence { key, extension, online } = e {
            eprintln!("presence {key} {extension}: {online:?}");
            if key == "a" && *extension == b_ext {
                b = *online;
            } else if key == "a" && *extension == c_ext {
                c = *online;
            }
        }
        (b == Some(true) && c == Some(false)).then_some(())
    });
    engine.send(SipCommand::Watch { key: "a".into(), extensions: vec![] });
    engine.shutdown();
}

#[test]
#[ignore]
fn pickup_from_blf() {
    let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
    let (engine, rx) = registered(&["a", "b", "c"]);
    let b_ext = ext("VOX_TEST_EXT_B");
    let (c_call, b_call) = c_rings_b(&engine, &rx, &b_ext);
    engine.send(SipCommand::MakeCall {
        key: "a".into(),
        uri: pickup_uri("**", &b_ext, &var("VOX_TEST_SERVER")),
    });
    let a_call = outgoing(&rx, "a");
    // A gets C's call: A and C are Confirmed, B's ringing leg is cancelled.
    let (mut up, mut b_gone) = (vec![], false);
    while up.len() < 2 || !b_gone {
        let e = wait(&rx, Duration::from_secs(10), "pickup", |e| match e {
            SipEvent::CallState { .. } | SipEvent::MediaError { .. } => Some(e.clone()),
            _ => None,
        });
        match e {
            SipEvent::CallState { call, state: CallPhase::Confirmed, .. } if call == a_call || call == c_call => up.push(call),
            SipEvent::CallState { call, state: CallPhase::Disconnected, .. } if call == b_call => b_gone = true,
            SipEvent::CallState { call, state: CallPhase::Disconnected, code } => panic!("call {call} ended ({code})"),
            SipEvent::MediaError { call, text } => panic!("media error on call {call}: {text}"),
            _ => {}
        }
    }
    // A and C talk to each other: A hanging up ends C's call.
    hang_up(engine, &rx, a_call, c_call);
}

/// A's box (9901@default) holds at least one new message: registering A brings an MWI NOTIFY saying so (solicited through
/// the account's SUBSCRIBE or unsolicited from the AOR's mailboxes, whichever comes first).
#[test]
#[ignore]
fn mwi_reports_new_voicemail() {
    let _guard = PJSUA.lock().unwrap_or_else(|e| e.into_inner());
    let (tx, rx) = channel();
    let engine = start(tx);
    add_account(&engine, "a");
    let (body, counts) = wait(&rx, Duration::from_secs(15), "MWI NOTIFY with a new message", |e| match e {
        SipEvent::Mwi { key, body } if key == "a" => parse_message_summary(body).filter(|(new, _)| *new >= 1).map(|c| (body.clone(), c)),
        SipEvent::Registration { key, code, active: false } => panic!("{key} failed to register ({code})"),
        _ => None,
    });
    eprintln!("MWI body:\n{body}\nparsed (new, old) = {counts:?}");
    engine.shutdown();
}
