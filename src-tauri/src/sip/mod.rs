//! SIP layer: a dedicated thread owns pjsua (through the C shim in `pjsip/vox.c`); the app talks to it with `SipCommand` and gets `SipEvent` back.
mod engine;
#[cfg(test)]
pub(crate) mod fake;
mod ffi;

pub use engine::{call_uri, normalize_dial, pickup_uri, SipEngine};

pub type AccId = i32;
pub type CallId = i32;

/// `key` is the persistent account id (accounts.json), never the pjsua account index.
pub enum SipCommand {
    /// Re-adding a key drops its watches: resend Watch.
    AddAccount {
        key: String,
        cfg: AccountCfg,
        password: String,
    },
    RemoveAccount(String),
    MakeCall {
        key: String,
        uri: String,
    },
    Answer(CallId),
    Hangup(CallId),
    Hold(CallId, bool),
    Mute(CallId, bool),
    Dtmf(CallId, String),
    /// Local keypad feedback tone ('0'-'9', '*', '#'; anything else is ignored), never sent to the remote.
    KeyTone(char),
    BlindTransfer(CallId, String),
    CompleteAttended {
        held: CallId,
        consult: CallId,
    },
    /// Re-adding a key drops its watches: resend Watch.
    Watch {
        key: String,
        extensions: Vec<String>,
    },
    ListAudioDevices(std::sync::mpsc::Sender<Vec<AudioDevice>>),
    SetAudioDevices {
        capture: Option<String>,
        playback: Option<String>,
    },
    /// Call volumes in percent (100 = unchanged, up to `store::MAX_CALL_VOLUME`).
    SetVolumes {
        mic: u16,
        speaker: u16,
    },
    /// RNNoise on the call microphone.
    SetNoiseSuppression(bool),
    NetworkChanged,
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountCfg {
    pub display_name: String,
    pub extension: String,
    pub auth_user: Option<String>,
    pub server: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SipEvent {
    Registration {
        key: String,
        code: u16,
        active: bool,
    },
    Incoming {
        key: String,
        call: CallId,
        remote: String,
    },
    CallState {
        call: CallId,
        state: CallPhase,
        code: u16,
    },
    MediaError {
        call: CallId,
        text: String,
    },
    Transfer {
        call: CallId,
        code: u16,
    },
    BlfNotify {
        key: String,
        extension: String,
        body: String,
    },
    /// Presence of a watched extension: Some(false) = closed (unregistered or unreachable), None = unknown.
    Presence {
        key: String,
        extension: String,
        online: Option<bool>,
    },
    /// Raw message-summary body (RFC 3842) of a voicemail NOTIFY for account `key`, parsed by `model::mwi`.
    Mwi {
        key: String,
        body: String,
    },
    /// Emitted once an outgoing call has been placed.
    Outgoing {
        key: String,
        call: CallId,
        remote: String,
    },
    /// Real hold state of our side, from the media status (a remote hold is not ours: false).
    Held {
        call: CallId,
        held: bool,
    },
    /// Mute state of our microphone on `call`, sent once the shim applied it.
    Muted {
        call: CallId,
        muted: bool,
    },
    /// An outgoing call could not be placed (`code` 0: no SIP answer, e.g. unknown account or local error).
    CallFailed {
        key: String,
        remote: String,
        code: u16,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CallPhase {
    Calling,
    Ringing,
    Early,
    Connecting,
    Confirmed,
    Disconnected,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct AudioDevice {
    pub name: String,
    pub input: bool,
    pub output: bool,
}
