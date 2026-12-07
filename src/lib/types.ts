// Mirrors the serialized Rust types (serde camelCase): model/state.rs, model/blf.rs, sip/mod.rs, store.rs.

export type RegView = { kind: "off" } | { kind: "registering" } | { kind: "ok" } | { kind: "failed"; reason: string };

export interface AccountView {
  key: string;
  label: string;
  reg: RegView;
  isDefault: boolean;
}

export type CallPhase = "calling" | "ringing" | "early" | "connecting" | "confirmed" | "disconnected";

export interface CallView {
  call: number;
  key: string;
  /** Dialable number (URI user part). */
  remote: string;
  /** Display name, else the number. */
  name: string;
  incoming: boolean;
  phase: CallPhase;
  held: boolean;
  muted: boolean;
  sinceMs: number | null;
  error: string | null;
}

export type BlfState = "unknown" | "idle" | "ringing" | "busy" | "unavailable";

export interface BlfView {
  key: string;
  /** Bare extension (the "name" part of a stored "ext|name" entry is only in Config). */
  extension: string;
  state: BlfState;
}

export interface AppState {
  accounts: AccountView[];
  calls: CallView[];
  blf: BlfView[];
  waiting: CallView | null;
  /** Outgoing calls that could not be placed since start. */
  failedDials: number;
  /** The custom ringtone could not be played (the default one rang). */
  ringError: string | null;
}

export interface Account {
  key: string;
  displayName: string;
  extension: string;
  authUser: string | null;
  server: string;
  pickupPrefix: string;
  /** "ext" or "ext|name". */
  blf: string[];
  isDefault: boolean;
}

export interface Settings {
  autostart: boolean;
  capture: string | null;
  playback: string | null;
  sipPort: number;
  /** Custom ringtone file (absolute path), null = default. */
  ringtone: string | null;
  /** Ring output (WASAPI name, not a PJSIP device), null = Windows default. */
  ringDevice: string | null;
  ringOnHeadset: boolean;
  /** Percent: call volumes 0-200 (100 = unchanged), ring volumes 0-100 (100 = file as is). */
  micVolume: number;
  speakerVolume: number;
  ringVolume: number;
  headsetRingVolume: number;
}

export interface Config {
  accounts: Account[];
  settings: Settings;
}

export interface HistoryEntry {
  key: string;
  remote: string;
  name: string;
  incoming: boolean;
  answered: boolean;
  atMs: number;
  durationS: number;
}

export interface AudioDevice {
  name: string;
  input: boolean;
  output: boolean;
}
