use super::blf::{parse_dialog_info, BlfState};
use super::mwi::parse_message_summary;
use super::{dial_number, display_remote};
use crate::i18n::{t, t_args};
use crate::sip::{CallId, CallPhase, SipEvent};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub key: String,
    /// Dialable number (URI user part).
    pub remote: String,
    /// Display name, else the number.
    #[serde(default)]
    pub name: String,
    pub incoming: bool,
    pub answered: bool,
    pub at_ms: u64,
    pub duration_s: u32,
    /// Outgoing call that found the line busy or was declined.
    #[serde(default)]
    pub busy: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", content = "reason", rename_all = "camelCase")]
pub enum RegView {
    Off,
    Registering,
    Ok,
    Failed(String),
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub key: String,
    pub label: String,
    pub reg: RegView,
    pub is_default: bool,
    /// Voicemail messages from the last MWI NOTIFY; back to 0 when the account goes off (removed or re-added).
    pub voicemail_new: u32,
    pub voicemail_old: u32,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CallView {
    pub call: CallId,
    pub key: String,
    /// Dialable number (URI user part).
    pub remote: String,
    /// Display name, else the number.
    pub name: String,
    pub incoming: bool,
    pub phase: CallPhase,
    pub held: bool,
    pub muted: bool,
    pub since_ms: Option<u64>,
    pub error: Option<String>,
    /// When the call started (history timestamp); not sent to the UI.
    #[serde(skip)]
    pub started_ms: u64,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BlfView {
    pub key: String,
    pub extension: String,
    /// What the tile shows: the dialog state, Unavailable when presence says closed and the dialog shows nothing going on.
    pub state: BlfState,
    #[serde(skip)]
    pub dialog: BlfState,
    /// Presence closed: unregistered or unreachable (Asterisk 13 reports those as a terminated dialog, like idle).
    #[serde(skip)]
    pub offline: bool,
}

/// How a third-party directory is doing (its settings are in the config).
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryView {
    pub id: String,
    pub updating: bool,
    /// Last successful update; None = never.
    pub updated_ms: Option<u64>,
    /// Contacts of the local copy.
    pub count: u32,
    /// Why the last update failed.
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Ring,
    WaitingBeep,
    StopRing,
    /// An outgoing call was rejected or found the line busy: the busy sound plays once (ring.rs).
    Busy,
    /// An answered call ended: play the hang-up sound.
    HangUp,
    History(HistoryEntry),
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    pub accounts: Vec<AccountView>,
    pub calls: Vec<CallView>,
    pub blf: Vec<BlfView>,
    pub waiting: Option<CallView>,
    /// Outgoing calls that could not be placed since start: the UI leaves a supervised transfer whose consult call failed.
    pub failed_dials: u32,
    /// The last outgoing call that found the line busy or was declined: the main window shows it for a few seconds.
    pub ended: Option<EndedView>,
    /// Set when the custom ringtone could not be played and the default one rang instead (ring.rs).
    pub ring_error: Option<String>,
    /// In the order of the config.
    pub directories: Vec<DirectoryView>,
    /// Locale of the UI texts ("en" or "fr"), resolved from the language setting by the app.
    pub locale: String,
    /// Incoming calls beyond the waiting one, oldest first: no UI, promoted to `waiting` when it frees.
    #[serde(skip)]
    pub queue: Vec<CallView>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EndedView {
    pub call: CallView,
    pub reason: String,
    /// When it ended: tells a new end from the one already shown.
    pub at_ms: u64,
}

pub fn reg_reason(code: u16) -> String {
    match code {
        200 => String::new(),
        401 | 403 => t("registration.badCredentials"),
        0 | 408 | 503 => t("registration.unreachable"),
        c => t_args("registration.error", &[("code", &c.to_string())]),
    }
}

fn new_call(key: &str, call: CallId, remote: &str, incoming: bool, phase: CallPhase, now_ms: u64) -> CallView {
    CallView {
        call,
        key: key.into(),
        remote: dial_number(remote),
        name: display_remote(remote),
        incoming,
        phase,
        held: false,
        muted: false,
        since_ms: None,
        error: None,
        started_ms: now_ms,
    }
}

/// A closed presence only overrides a quiet dialog: a ringing or busy extension shows as such even if presence lags.
fn shown(dialog: BlfState, offline: bool) -> BlfState {
    if offline && matches!(dialog, BlfState::Idle | BlfState::Unknown) {
        BlfState::Unavailable
    } else {
        dialog
    }
}

fn is_ringing(p: CallPhase) -> bool {
    matches!(p, CallPhase::Calling | CallPhase::Ringing | CallPhase::Early)
}

fn history_of(c: &CallView, now_ms: u64) -> HistoryEntry {
    HistoryEntry {
        key: c.key.clone(),
        remote: c.remote.clone(),
        name: c.name.clone(),
        incoming: c.incoming,
        answered: c.since_ms.is_some(),
        at_ms: c.started_ms,
        duration_s: c.since_ms.map_or(0, |s| (now_ms.saturating_sub(s) / 1000) as u32),
        busy: false,
    }
}

impl AppState {
    pub fn set_accounts(&mut self, accounts: Vec<(String, String, bool)>) {
        let old = std::mem::take(&mut self.accounts);
        self.accounts = accounts
            .into_iter()
            .map(|(key, label, is_default)| {
                let prev = old.iter().find(|a| a.key == key);
                AccountView {
                    reg: prev.map_or(RegView::Off, |a| a.reg.clone()),
                    voicemail_new: prev.map_or(0, |a| a.voicemail_new),
                    voicemail_old: prev.map_or(0, |a| a.voicemail_old),
                    key,
                    label,
                    is_default,
                }
            })
            .collect();
        let accounts = &self.accounts;
        self.blf.retain(|b| accounts.iter().any(|a| a.key == b.key));
    }

    pub fn set_watched(&mut self, key: &str, extensions: Vec<String>) {
        let mut old = std::mem::take(&mut self.blf);
        let mut fresh = Vec::new();
        for ext in extensions {
            let kept = old.iter().find(|b| b.key == key && b.extension == ext).cloned();
            fresh.push(kept.unwrap_or(BlfView {
                key: key.into(),
                extension: ext,
                state: BlfState::Unknown,
                dialog: BlfState::Unknown,
                offline: false,
            }));
        }
        old.retain(|b| b.key != key);
        old.extend(fresh);
        self.blf = old;
    }

    /// The user retries an action (e.g. a transfer): the previous error goes away.
    pub fn clear_error(&mut self, call: CallId) {
        if let Some(c) = self.find_call(call) {
            c.error = None;
        }
    }

    /// Voxophone quits: takes every call out, as history entries (their later end events find nothing).
    pub fn take_calls(&mut self, now_ms: u64) -> Vec<HistoryEntry> {
        let calls = self.calls.drain(..).chain(self.waiting.take()).chain(self.queue.drain(..));
        calls.map(|c| history_of(&c, now_ms)).collect()
    }

    pub fn find_call(&mut self, call: CallId) -> Option<&mut CallView> {
        let waiting = self.waiting.as_mut().filter(|w| w.call == call);
        let active = self.calls.iter_mut().find(|c| c.call == call);
        let queued = self.queue.iter_mut().find(|c| c.call == call);
        active.or(waiting).or(queued)
    }

    /// The waiting slot freed: the oldest queued call takes it.
    fn promote_queued(&mut self) {
        if self.waiting.is_none() && !self.queue.is_empty() {
            self.waiting = Some(self.queue.remove(0));
        }
    }

    /// `calls` holds at most one call; any further incoming call waits.
    fn busy(&self) -> bool {
        !self.calls.is_empty()
    }

    pub fn apply(&mut self, ev: &SipEvent, now_ms: u64) -> Vec<Effect> {
        match ev {
            SipEvent::Registration { key, code, active } => {
                let reg = match (*active, *code) {
                    (true, 200) => RegView::Ok,
                    (_, 100..=199) => RegView::Registering,
                    (false, 200) => RegView::Off,
                    _ => RegView::Failed(reg_reason(*code)),
                };
                if let Some(a) = self.accounts.iter_mut().find(|a| a.key == *key) {
                    // Off = removed or about to be re-added (engine::remove): the server sends fresh counts after the new SUBSCRIBE.
                    if reg == RegView::Off {
                        (a.voicemail_new, a.voicemail_old) = (0, 0);
                    }
                    a.reg = reg;
                }
                vec![]
            }
            SipEvent::Mwi { key, body } => {
                if let (Some(a), Some((new, old))) = (self.accounts.iter_mut().find(|a| a.key == *key), parse_message_summary(body)) {
                    (a.voicemail_new, a.voicemail_old) = (new, old);
                }
                vec![]
            }
            SipEvent::Incoming { key, call, remote } => {
                let view = new_call(key, *call, remote, true, CallPhase::Ringing, now_ms);
                if !self.busy() {
                    self.calls.push(view);
                    vec![Effect::Ring]
                } else if self.waiting.is_none() {
                    self.waiting = Some(view);
                    vec![Effect::WaitingBeep]
                } else {
                    // The engine already beeped for it, as for any call arriving during a call.
                    self.queue.push(view);
                    vec![]
                }
            }
            SipEvent::Outgoing { key, call, remote } => {
                self.calls.push(new_call(key, *call, remote, false, CallPhase::Calling, now_ms));
                vec![]
            }
            SipEvent::CallState { call, state, code } => {
                if *state != CallPhase::Disconnected {
                    let mut fx = Vec::new();
                    let in_calls = self.calls.iter().any(|c| c.call == *call);
                    if let Some(c) = self.find_call(*call) {
                        let answered = matches!(*state, CallPhase::Connecting | CallPhase::Confirmed);
                        if in_calls && c.incoming && answered && is_ringing(c.phase) {
                            fx.push(Effect::StopRing);
                        }
                        c.phase = *state;
                        if *state == CallPhase::Confirmed {
                            c.since_ms = Some(now_ms);
                        }
                    }
                    return fx;
                }
                if let Some(pos) = self.queue.iter().position(|c| c.call == *call) {
                    let q = self.queue.remove(pos);
                    return vec![Effect::History(history_of(&q, now_ms))];
                }
                if self.waiting.as_ref().is_some_and(|w| w.call == *call) {
                    let w = self.waiting.take().unwrap();
                    self.promote_queued();
                    let hist = Effect::History(history_of(&w, now_ms));
                    return if *code == 486 { vec![Effect::HangUp, hist] } else { vec![hist] };
                }
                let Some(pos) = self.calls.iter().position(|c| c.call == *call) else { return vec![] };
                let c = self.calls.remove(pos);
                let mut fx = Vec::new();
                if c.incoming && is_ringing(c.phase) {
                    fx.push(Effect::StopRing);
                }
                // 486 Busy Here (also what Asterisk sends when the callee declines), 600 Busy Everywhere, 603 Decline. Any other end of an outgoing or answered call (487 = we cancelled) plays the hang-up sound, so does an incoming call we
                // declined (the engine answers 486; a caller who gives up is 487, a missed call stays silent).
                let mut entry = history_of(&c, now_ms);
                if !c.incoming && c.since_ms.is_none() && matches!(code, 486 | 600 | 603) {
                    fx.push(Effect::Busy);
                    entry.busy = true;
                    let reason = t(if *code == 603 { "call.declined" } else { "call.busy" });
                    self.ended = Some(EndedView { call: c, reason, at_ms: now_ms });
                } else if c.since_ms.is_some() || !c.incoming || *code == 486 {
                    fx.push(Effect::HangUp);
                }
                fx.push(Effect::History(entry));
                if !self.busy() {
                    if let Some(w) = self.waiting.take() {
                        self.calls.push(w);
                        fx.push(Effect::Ring);
                        self.promote_queued();
                    }
                }
                fx
            }
            SipEvent::Held { call, held } => {
                // A media status change settles any earlier hold or transfer error.
                if let Some(c) = self.find_call(*call) {
                    c.held = *held;
                    c.error = None;
                }
                vec![]
            }
            SipEvent::Muted { call, muted } => {
                if let Some(c) = self.find_call(*call) {
                    c.muted = *muted;
                }
                vec![]
            }
            SipEvent::CallFailed { key, remote, .. } => {
                self.failed_dials += 1;
                vec![Effect::History(history_of(&new_call(key, -1, remote, false, CallPhase::Disconnected, now_ms), now_ms))]
            }
            SipEvent::MediaError { call, text } => {
                if let Some(c) = self.find_call(*call) {
                    c.error = Some(text.clone());
                }
                vec![]
            }
            SipEvent::Transfer { call, code } => {
                if *code >= 300 {
                    if let Some(c) = self.find_call(*call) {
                        c.error = Some(t("call.transferRefused"));
                    }
                }
                vec![]
            }
            SipEvent::BlfNotify { key, extension, body } => {
                if let Some(b) = self.blf.iter_mut().find(|b| b.key == *key && b.extension == *extension) {
                    b.dialog = parse_dialog_info(body);
                    b.state = shown(b.dialog, b.offline);
                }
                vec![]
            }
            SipEvent::Presence { key, extension, online } => {
                if let Some(b) = self.blf.iter_mut().find(|b| b.key == *key && b.extension == *extension) {
                    b.offline = *online == Some(false);
                    b.state = shown(b.dialog, b.offline);
                }
                vec![]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn incoming(call: CallId) -> SipEvent {
        SipEvent::Incoming { key: "a".into(), call, remote: "201".into() }
    }
    fn phase(call: CallId, state: CallPhase) -> SipEvent {
        SipEvent::CallState { call, state, code: 200 }
    }
    fn st() -> AppState {
        let mut s = AppState::default();
        s.set_accounts(vec![("a".into(), "A".into(), true)]);
        s
    }

    #[test]
    fn rejected_outgoing_call_plays_busy() {
        let out = |call| SipEvent::Outgoing { key: "a".into(), call, remote: "202".into() };
        let end = |call, code| SipEvent::CallState { call, state: CallPhase::Disconnected, code };
        let mut s = st();
        for (code, busy) in [(486, true), (603, true), (600, true), (487, false), (404, false)] {
            s.apply(&out(1), 0);
            let fx = s.apply(&end(1, code), 1);
            assert_eq!(fx.contains(&Effect::Busy), busy, "{code}");
            assert_eq!(fx.contains(&Effect::HangUp), !busy, "{code}");
            assert!(fx.iter().any(|e| matches!(e, Effect::History(h) if h.busy == busy)), "{code}");
            assert_eq!(s.ended.take().map(|e| e.reason), busy.then(|| t(if code == 603 { "call.declined" } else { "call.busy" })), "{code}");
        }
        // Answered then ended: no busy sound, whatever the code.
        s.apply(&out(1), 0);
        s.apply(&phase(1, CallPhase::Confirmed), 1);
        let fx = s.apply(&end(1, 486), 2);
        assert!(!fx.contains(&Effect::Busy) && fx.contains(&Effect::HangUp));
        // Incoming call we declined: hang-up sound, never busy; the caller giving up (487) is a silent missed call.
        s.apply(&incoming(2), 0);
        let fx = s.apply(&end(2, 486), 1);
        assert!(!fx.contains(&Effect::Busy) && fx.contains(&Effect::HangUp));
        s.apply(&incoming(2), 0);
        assert!(!s.apply(&end(2, 487), 1).contains(&Effect::HangUp));
        // Answered incoming call ended.
        s.apply(&incoming(3), 0);
        s.apply(&phase(3, CallPhase::Confirmed), 1);
        assert!(s.apply(&end(3, 200), 2).contains(&Effect::HangUp));
    }

    #[test]
    fn incoming_uri_splits_number_and_name() {
        let mut s = st();
        let remote = r#""Lionel" <sip:40@94.103.97.120>"#.to_string();
        s.apply(&SipEvent::Incoming { key: "a".into(), call: 1, remote }, 0);
        assert_eq!((s.calls[0].remote.as_str(), s.calls[0].name.as_str()), ("40", "Lionel"));
        let fx = s.apply(&phase(1, CallPhase::Disconnected), 1);
        assert!(matches!(&fx[..], [Effect::StopRing, Effect::History(h)] if h.remote == "40" && h.name == "Lionel"));
    }

    #[test]
    fn incoming_while_idle_rings() {
        let mut s = st();
        assert_eq!(s.apply(&incoming(1), 10), vec![Effect::Ring]);
        assert_eq!(s.calls.len(), 1);
        assert!(s.waiting.is_none());
    }

    #[test]
    fn second_incoming_during_call_goes_to_waiting() {
        let mut s = st();
        s.apply(&incoming(1), 0);
        s.apply(&phase(1, CallPhase::Confirmed), 1);
        assert_eq!(s.apply(&incoming(2), 2), vec![Effect::WaitingBeep]);
        assert_eq!(s.calls.len(), 1);
        assert_eq!(s.waiting.as_ref().unwrap().call, 2);
    }

    #[test]
    fn waiting_becomes_incoming_when_call_ends() {
        let mut s = st();
        s.apply(&incoming(1), 0);
        s.apply(&phase(1, CallPhase::Confirmed), 1000);
        s.apply(&incoming(2), 2000);
        let fx = s.apply(&phase(1, CallPhase::Disconnected), 5000);
        assert!(matches!(&fx[..], [Effect::HangUp, Effect::History(_), Effect::Ring]));
        assert!(s.waiting.is_none());
        assert_eq!(s.calls.len(), 1);
        assert_eq!(s.calls[0].call, 2);
    }

    #[test]
    fn waiting_call_hanging_up_is_cleared() {
        let mut s = st();
        s.apply(&incoming(1), 0);
        s.apply(&phase(1, CallPhase::Confirmed), 1);
        s.apply(&incoming(2), 2);
        let fx = s.apply(&phase(2, CallPhase::Disconnected), 3);
        assert!(matches!(&fx[..], [Effect::History(h)] if !h.answered));
        assert!(s.waiting.is_none());
        assert_eq!(s.calls.len(), 1);
    }

    #[test]
    fn media_error_keeps_call_active() {
        let mut s = st();
        s.apply(&incoming(1), 0);
        s.apply(&phase(1, CallPhase::Confirmed), 1);
        s.apply(&SipEvent::MediaError { call: 1, text: "Casque débranché".into() }, 2);
        assert_eq!(s.calls[0].error.as_deref(), Some("Casque débranché"));
        assert_eq!(s.calls[0].phase, CallPhase::Confirmed);
    }

    #[test]
    fn held_event_clears_previous_error() {
        let mut s = st();
        s.apply(&incoming(1), 0);
        s.apply(&phase(1, CallPhase::Confirmed), 1);
        s.apply(
            &SipEvent::MediaError {
                call: 1,
                text: "Mise en attente impossible".into(),
            },
            2,
        );
        s.apply(&SipEvent::Held { call: 1, held: true }, 3);
        assert_eq!(s.calls[0].error, None);
    }

    #[test]
    fn transfer_retry_clears_error() {
        let mut s = st();
        s.apply(&incoming(1), 0);
        s.apply(&SipEvent::Transfer { call: 1, code: 486 }, 1);
        assert_eq!(s.calls[0].error.as_deref(), Some("Transfert refusé"));
        s.clear_error(1);
        assert_eq!(s.calls[0].error, None);
    }

    #[test]
    fn disconnect_produces_history() {
        let mut s = st();
        s.apply(&incoming(1), 100);
        s.apply(&phase(1, CallPhase::Confirmed), 1000);
        let fx = s.apply(&phase(1, CallPhase::Disconnected), 8500);
        assert_eq!(
            fx,
            vec![
                Effect::HangUp,
                Effect::History(HistoryEntry {
                    key: "a".into(),
                    remote: "201".into(),
                    name: "201".into(),
                    incoming: true,
                    answered: true,
                    at_ms: 100,
                    duration_s: 7,
                    busy: false,
                })
            ]
        );
        assert!(s.calls.is_empty());

        s.apply(&incoming(2), 200);
        let fx = s.apply(&phase(2, CallPhase::Disconnected), 9000);
        assert_eq!(fx[0], Effect::StopRing);
        assert!(matches!(&fx[1], Effect::History(h) if !h.answered && h.duration_s == 0 && h.at_ms == 200));
    }

    #[test]
    fn answering_stops_ring() {
        let mut s = st();
        s.apply(&incoming(1), 0);
        assert_eq!(s.apply(&phase(1, CallPhase::Connecting), 1), vec![Effect::StopRing]);
        assert!(s.apply(&phase(1, CallPhase::Confirmed), 2).is_empty());
        // promoted waiting call also stops its ring when answered
        s.apply(&incoming(2), 3);
        s.apply(&phase(1, CallPhase::Disconnected), 4);
        assert_eq!(s.apply(&phase(2, CallPhase::Confirmed), 5), vec![Effect::StopRing]);
    }

    #[test]
    fn second_incoming_while_first_rings_goes_to_waiting() {
        let mut s = st();
        s.apply(&incoming(1), 0);
        assert_eq!(s.apply(&incoming(2), 1), vec![Effect::WaitingBeep]);
        assert_eq!(s.calls.len(), 1);
        assert_eq!(s.waiting.as_ref().unwrap().call, 2);
    }

    /// Calls 1 (confirmed) and 2 (waiting), then 3 arrives.
    fn three_calls() -> AppState {
        let mut s = st();
        s.apply(&incoming(1), 0);
        s.apply(&phase(1, CallPhase::Confirmed), 1);
        s.apply(&incoming(2), 2);
        assert!(s.apply(&incoming(3), 3).is_empty());
        assert_eq!((s.calls.len(), s.waiting.as_ref().unwrap().call, s.queue.len()), (1, 2, 1));
        s
    }

    #[test]
    fn third_incoming_is_queued_and_not_sent_to_the_ui() {
        let s = three_calls();
        assert!(serde_json::to_value(&s).unwrap().get("queue").is_none());
    }

    #[test]
    fn queued_call_waits_once_the_waiting_call_leaves() {
        let mut s = three_calls();
        s.apply(&phase(2, CallPhase::Disconnected), 4);
        assert_eq!(s.waiting.as_ref().unwrap().call, 3);
        assert!(s.queue.is_empty());
    }

    #[test]
    fn queued_call_moves_up_when_the_call_ends() {
        let mut s = three_calls();
        let fx = s.apply(&phase(1, CallPhase::Disconnected), 4);
        assert!(matches!(&fx[..], [Effect::HangUp, Effect::History(_), Effect::Ring]));
        assert_eq!((s.calls[0].call, s.waiting.as_ref().unwrap().call), (2, 3));
        assert!(s.queue.is_empty());
    }

    #[test]
    fn queued_call_hanging_up_is_a_missed_call() {
        let mut s = three_calls();
        let fx = s.apply(&phase(3, CallPhase::Disconnected), 9);
        assert!(matches!(&fx[..], [Effect::History(h)] if h.incoming && !h.answered && h.at_ms == 3));
        assert!(s.queue.is_empty());
        assert_eq!(s.waiting.as_ref().unwrap().call, 2);
    }

    #[test]
    fn quitting_takes_every_call_once() {
        let mut s = three_calls();
        s.calls[0].since_ms = Some(1000);
        let taken = s.take_calls(6000);
        assert_eq!(taken.iter().map(|h| (h.answered, h.duration_s)).collect::<Vec<_>>(), [(true, 5), (false, 0), (false, 0)]);
        assert!(s.apply(&phase(2, CallPhase::Disconnected), 6001).is_empty());
        assert!(s.take_calls(6002).is_empty());
    }

    #[test]
    fn declined_waiting_call_plays_hang_up() {
        let mut s = three_calls();
        let fx = s.apply(
            &SipEvent::CallState {
                call: 2,
                state: CallPhase::Disconnected,
                code: 486,
            },
            9,
        );
        assert!(matches!(&fx[..], [Effect::HangUp, Effect::History(h)] if h.incoming && !h.answered));
    }

    #[test]
    fn outgoing_call_flow() {
        let mut s = st();
        s.apply(&SipEvent::Outgoing { key: "a".into(), call: 3, remote: "300".into() }, 5);
        assert!(!s.calls[0].incoming);
        assert_eq!(s.apply(&incoming(4), 6), vec![Effect::WaitingBeep]);
        let fx = s.apply(&phase(3, CallPhase::Disconnected), 7);
        assert!(matches!(&fx[..], [Effect::HangUp, Effect::History(h), Effect::Ring] if !h.incoming));
    }

    #[test]
    fn held_event_sets_flag() {
        let mut s = st();
        s.apply(&incoming(1), 0);
        s.apply(&phase(1, CallPhase::Confirmed), 1);
        assert!(s.apply(&SipEvent::Held { call: 1, held: true }, 2).is_empty());
        assert!(s.calls[0].held);
        s.apply(&SipEvent::Held { call: 1, held: false }, 3);
        assert!(!s.calls[0].held);
    }

    #[test]
    fn muted_event_sets_flag() {
        let mut s = st();
        s.apply(&incoming(1), 0);
        s.apply(&SipEvent::Muted { call: 1, muted: true }, 1);
        assert!(s.calls[0].muted);
        s.apply(&SipEvent::Muted { call: 1, muted: false }, 2);
        assert!(!s.calls[0].muted);
    }

    #[test]
    fn held_event_for_unknown_call_is_ignored() {
        let mut s = st();
        s.apply(&incoming(1), 0);
        let before = s.clone();
        assert!(s.apply(&SipEvent::Held { call: 9, held: true }, 1).is_empty());
        assert_eq!(s, before);
    }

    #[test]
    fn failed_outgoing_goes_to_history() {
        let mut s = st();
        let fx = s.apply(&SipEvent::CallFailed { key: "a".into(), remote: "9902".into(), code: 0 }, 42);
        assert_eq!(s.failed_dials, 1);
        assert_eq!(
            fx,
            vec![Effect::History(HistoryEntry {
                key: "a".into(),
                remote: "9902".into(),
                name: "9902".into(),
                incoming: false,
                answered: false,
                at_ms: 42,
                duration_s: 0,
                busy: false,
            })]
        );
        assert!(s.calls.is_empty());
    }

    #[test]
    fn transfer_failure_sets_error() {
        let mut s = st();
        s.apply(&incoming(1), 0);
        s.apply(&phase(1, CallPhase::Confirmed), 1);
        s.apply(&SipEvent::Transfer { call: 1, code: 200 }, 2);
        assert!(s.calls[0].error.is_none());
        s.apply(&SipEvent::Transfer { call: 1, code: 486 }, 3);
        assert_eq!(s.calls[0].error.as_deref(), Some("Transfert refusé"));
        assert_eq!(s.calls.len(), 1);
    }

    #[test]
    fn reg_reason_maps_status_codes() {
        for c in [401, 403] {
            assert_eq!(reg_reason(c), "Mot de passe ou identifiant incorrect");
        }
        for c in [408, 503, 0] {
            assert_eq!(reg_reason(c), "Serveur injoignable");
        }
        assert_eq!(reg_reason(200), "");
        assert_eq!(reg_reason(500), "Erreur d'enregistrement (500)");
    }

    #[test]
    fn registration_states() {
        let mut s = st();
        let reg = |code, active| SipEvent::Registration { key: "a".into(), code, active };
        s.apply(&reg(100, true), 0);
        assert_eq!(s.accounts[0].reg, RegView::Registering);
        s.apply(&reg(200, true), 0);
        assert_eq!(s.accounts[0].reg, RegView::Ok);
        s.apply(&reg(401, true), 0);
        assert_eq!(s.accounts[0].reg, RegView::Failed("Mot de passe ou identifiant incorrect".into()));
        s.apply(&reg(200, false), 0);
        assert_eq!(s.accounts[0].reg, RegView::Off);
        assert_eq!(serde_json::to_string(&RegView::Failed("x".into())).unwrap(), r#"{"kind":"failed","reason":"x"}"#);
    }

    #[test]
    fn mwi_counts_follow_the_account() {
        let mut s = st();
        s.set_accounts(vec![("a".into(), "A".into(), true), ("b".into(), "B".into(), false)]);
        let mwi = |key: &str, body: &str| SipEvent::Mwi { key: key.into(), body: body.into() };
        s.apply(&mwi("a", "Messages-Waiting: yes\r\nVoice-Message: 2/3 (0/0)\r\n"), 0);
        assert_eq!((s.accounts[0].voicemail_new, s.accounts[0].voicemail_old, s.accounts[1].voicemail_new), (2, 3, 0));
        // Garbage keeps the counts; renaming the account too.
        s.apply(&mwi("a", "garbage"), 0);
        s.set_accounts(vec![("a".into(), "A2".into(), true), ("b".into(), "B".into(), false)]);
        assert_eq!((s.accounts[0].voicemail_new, s.accounts[0].voicemail_old), (2, 3));
        let json = serde_json::to_value(&s.accounts[0]).unwrap();
        assert_eq!((json["voicemailNew"].as_u64(), json["voicemailOld"].as_u64()), (Some(2), Some(3)));
        // A failed registration keeps them, off (removed or re-added) resets them.
        s.apply(&SipEvent::Registration { key: "a".into(), code: 503, active: false }, 0);
        assert_eq!(s.accounts[0].voicemail_new, 2);
        s.apply(&SipEvent::Registration { key: "a".into(), code: 200, active: false }, 0);
        assert_eq!((s.accounts[0].voicemail_new, s.accounts[0].voicemail_old), (0, 0));
    }

    #[test]
    fn accounts_and_blf_bookkeeping() {
        let mut s = st();
        s.apply(&SipEvent::Registration { key: "a".into(), code: 200, active: true }, 0);
        s.set_watched("a", vec!["101".into(), "102".into()]);
        let busy = r#"<dialog-info><dialog id="1"><state>confirmed</state></dialog></dialog-info>"#;
        s.apply(
            &SipEvent::BlfNotify {
                key: "a".into(),
                extension: "101".into(),
                body: busy.into(),
            },
            0,
        );
        s.apply(
            &SipEvent::BlfNotify {
                key: "zz".into(),
                extension: "101".into(),
                body: busy.into(),
            },
            0,
        );
        assert_eq!(s.blf[0].state, BlfState::Busy);
        let presence = |online| SipEvent::Presence {
            key: "a".into(),
            extension: "101".into(),
            online,
        };
        s.apply(&presence(Some(false)), 0);
        assert_eq!(s.blf[0].state, BlfState::Busy, "a busy dialog wins over closed presence");
        let idle = r#"<dialog-info><dialog id="1"><state>terminated</state></dialog></dialog-info>"#;
        s.apply(
            &SipEvent::BlfNotify {
                key: "a".into(),
                extension: "101".into(),
                body: idle.into(),
            },
            0,
        );
        assert_eq!(s.blf[0].state, BlfState::Unavailable, "unregistered: idle dialog, closed presence");
        s.apply(&presence(None), 0);
        assert_eq!(s.blf[0].state, BlfState::Idle, "unknown presence falls back to the dialog");
        s.apply(&presence(Some(false)), 0);
        s.apply(
            &SipEvent::BlfNotify {
                key: "a".into(),
                extension: "101".into(),
                body: busy.into(),
            },
            0,
        );
        s.set_watched("a", vec!["101".into(), "103".into()]);
        assert_eq!(s.blf[0].state, BlfState::Busy);
        assert!(s.blf[0].offline, "kept across set_watched");
        assert_eq!(s.blf[1].state, BlfState::Unknown);
        s.set_accounts(vec![("a".into(), "A2".into(), false), ("b".into(), "B".into(), true)]);
        assert_eq!(s.accounts[0].reg, RegView::Ok);
        assert_eq!(s.accounts[1].reg, RegView::Off);
        s.set_accounts(vec![("b".into(), "B".into(), true)]);
        assert!(s.blf.is_empty());
    }
}
