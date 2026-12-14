// Mirrors the serialized Rust types (serde camelCase): model/state.rs, model/blf.rs, sip/mod.rs, store.rs.

export type RegView = { kind: "off" } | { kind: "registering" } | { kind: "ok" } | { kind: "failed"; reason: string };

export interface AccountView {
    key: string;
    label: string;
    reg: RegView;
    isDefault: boolean;
    /** Voicemail messages from the last MWI NOTIFY. */
    voicemailNew: number;
    voicemailOld: number;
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

export type HotkeyKind = "blf" | "speedDial" | "code" | "separator";

/** A button of the account's 4-column grid, at its cell (row-major, 0-based, gaps allowed). */
export interface Hotkey {
    kind: HotkeyKind;
    /** Extension (blf), number or feature code (speedDial, code); empty for a separator. */
    target: string;
    /** Label; the title of a separator. */
    name: string;
    position: number;
    /** What a speedDial does during a call. */
    inCall: "transfer" | "dtmf" | "none";
    /** The tile shows the target next to the name (always when there is no name). */
    showTarget: boolean;
    /** Calls to or from the target go to the history. */
    inHistory: boolean;
}

export interface BlfView {
    key: string;
    /** Extension only: the name and grid position are in the account's Hotkey (Config). */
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
    /** The last outgoing call that found the line busy or was declined. */
    ended: EndedView | null;
    /** In the order of the config. */
    directories: DirectoryView[];
    /** Locale of the UI texts: "en" or "fr". */
    locale: string;
}

/** How a directory is doing (its settings are in the Config). */
export interface DirectoryView {
    id: string;
    /** Running or queued. */
    updating: boolean;
    /** Last successful update, null = never. */
    updatedMs: number | null;
    /** Contacts of the local copy. */
    count: number;
    /** Why the last update failed. */
    error: string | null;
}

export interface EndedView {
    call: CallView;
    /** "Occupé" or "Appel refusé". */
    reason: string;
    /** When it ended: tells a new end from the one already shown. */
    atMs: number;
}

export interface Account {
    key: string;
    displayName: string;
    extension: string;
    authUser: string | null;
    server: string;
    pickupPrefix: string;
    voicemailNumber: string;
    hotkeys: Hotkey[];
    isDefault: boolean;
    /** Off: not registered and hidden from the main window. */
    enabled: boolean;
    /** Ids of the directories whose contacts this account sees. */
    directories: string[];
}

export type NamePart = "first" | "last";

export interface Settings {
    autostart: boolean;
    keepInTray: boolean;
    showOnCall: boolean;
    /** One phonebook per account (true) or shared by all. */
    phonebookPerAccount: boolean;
    /** How the names of contacts are written. */
    namesStartWith: NamePart;
    /** Order of the contact lists. */
    sortNamesBy: NamePart;
    noiseSuppression: boolean;
    capture: string | null;
    playback: string | null;
    sipPort: number;
    /** Custom ringtone file (absolute path), null = default. */
    ringtone: string | null;
    /** Percent: call volumes 0-200 (100 = unchanged), ring volumes 0-100 (100 = file as is). */
    micVolume: number;
    speakerVolume: number;
    ringVolume: number;
    /** "system", "en" or "fr". */
    language: string;
}

/** A third-party source of contacts, shared by the accounts that tick it. */
export interface Directory {
    id: string;
    name: string;
    /** Only "exchange" so far. */
    kind: string;
    server: string;
    /** null = the Windows session. */
    username: string | null;
    folders: DirectoryFolder[];
}

export interface DirectoryFolder {
    id: string;
    path: string;
    /** Items in the folder, only in the answer of `directory_folders`. */
    count?: number;
}

export interface Config {
    accounts: Account[];
    settings: Settings;
    directories: Directory[];
}

export interface Contact {
    id: string;
    key: string;
    firstName: string;
    /** Also holds a name that is not known in two parts. */
    lastName: string;
    company: string;
    internal: string;
    landline: string;
    mobile: string;
    /** Id of the directory it comes from, absent for a local contact. The `id` of a directory contact changes with the updates. */
    directory?: string;
}

export interface ImportResult {
    contacts: Contact[];
    added: number;
    updated: number;
    skipped: number;
}

export interface HistoryEntry {
    key: string;
    remote: string;
    name: string;
    incoming: boolean;
    answered: boolean;
    atMs: number;
    durationS: number;
    /** Outgoing call that found the line busy or was declined. */
    busy: boolean;
}

export interface AudioDevice {
    name: string;
    input: boolean;
    output: boolean;
}
