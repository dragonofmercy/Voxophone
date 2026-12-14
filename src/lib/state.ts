import { listen } from "@tauri-apps/api/event";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { markRaw, reactive } from "vue";
import { getConfig, getContacts, getHistory, getState, openWindow } from "./api";
import { setLocale, t } from "./i18n";
import type { Account, AppState, BlfState, Config, Contact, Directory, EndedView, HistoryEntry } from "./types";

/** How long the call panel stays on a busy or declined call. */
const ENDED_MS = 3000;

/** Label of a call or history entry: name, else number, never a host. */
export const who = (c: { name: string; remote: string }) => c.name || c.remote || t("common.unknown");

/** `s` seconds as mm:ss, h:mm:ss from an hour. */
export function duration(s: number) {
    s = Math.max(0, Math.floor(s));
    const p = (n: number) => String(n).padStart(2, "0");
    const h = Math.floor(s / 3600);
    return (h ? `${h}:` : "") + `${p(Math.floor(s / 60) % 60)}:${p(s % 60)}`;
}

/** Window label: "main" or "settings" (tray.rs open_window). Each window has its own store. */
export const view = getCurrentWindow().label;

class Store {
    app: AppState = { accounts: [], calls: [], blf: [], waiting: null, failedDials: 0, ringError: null, ended: null, directories: [], locale: "en" };
    config: Config = {
        accounts: [],
        settings: {
            autostart: false,
            keepInTray: true,
            showOnCall: true,
            phonebookPerAccount: true,
            noiseSuppression: true,
            capture: null,
            playback: null,
            sipPort: 0,
            ringtone: null,
            micVolume: 100,
            speakerVolume: 100,
            ringVolume: 100,
            language: "system",
        },
        directories: [],
    };
    history: HistoryEntry[] = [];
    /** Contacts of all accounts and directories (main window only), replaced by the results of the mutating commands. */
    contacts: Contact[] = [];
    /** Tab under the call strip. */
    tab: "recents" | "contacts" | "directory" = "recents";
    /** Contact being edited in ContactForm (blank id = new). */
    contact: Contact | null = null;
    /** Account keys seen by the last config (main window): deleting an account can remove contacts, so a change re-reads them. */
    private contactKeys: string | null = null;
    /** Last failed command, shown under the account bar until the next action. */
    error: string | null = null;
    /** Transfer panel open for `call` (the first call), with its target field. `consulting` during a supervised transfer: `call` is on hold and the other call is the consult call. */
    transfer: { call: number; target: string; consulting: boolean } | null = null;
    /** Set once the first `get_config` answered (an empty account list before that means nothing). */
    loaded = false;
    /** Settings window section, from the URL hash then from `section` events (tray.rs open_window). */
    section = location.hash.slice(1) || "general";
    /** Keypad shown in the call strip: a UI preference kept across calls and restarts. */
    keypad = localStorage.getItem("keypad") !== "hidden";
    /** Busy or declined call the call panel shows for a few seconds after it ended. */
    ended: EndedView | null = null;
    /** `atMs` of the last end seen; undefined until the first state, whose end is old news (window reopened). */
    private endedAt: number | null | undefined = undefined;
    /** Account being edited (blank key = new account) in AccountForm. */
    form: Account | null = null;
    /** Directory being edited (blank id = new) in DirectoryForm. */
    directory: Directory | null = null;

    /** The account picked in the account bar (the default one): its hotkeys and history are shown. */
    get account() {
        return this.config.accounts.find((a) => a.isDefault) ?? this.config.accounts[0];
    }

    /** The consult call of a supervised transfer, once placed. */
    get consult() {
        const t = this.transfer;
        return t?.consulting ? (this.app.calls.find((c) => c.call !== t.call) ?? null) : null;
    }

    /** The call the call panel controls: the consult call during a supervised transfer, else the first call. */
    get call() {
        return this.consult ?? this.app.calls[0] ?? null;
    }

    /** The first call, on hold while the consult call is up (shown as a compact line). */
    get held() {
        return this.consult ? (this.app.calls.find((c) => c.call === this.transfer?.call) ?? null) : null;
    }

    /** Opens the transfer panel on the current call, or changes its target while no supervised transfer runs. */
    transferTo(target: string) {
        if (this.transfer) {
            if (!this.transfer.consulting) this.transfer.target = target;
        } else if (this.call) this.transfer = { call: this.call.call, target, consulting: false };
    }

    /** The current call while it is an incoming call not answered yet. */
    get ringing() {
        const c = this.call;
        return c && c.incoming && ["calling", "ringing", "early"].includes(c.phase) ? c : null;
    }

    /** Resolves to the unlisten function of the subscriptions. */
    async init() {
        const unlisten = [await listen<AppState>("state", (e) => this.apply(e.payload))];
        getState().then((s) => this.apply(s), this.fail);
        if (view === "main") {
            // Sent when the contacts of a directory changed.
            unlisten.push(await listen("contacts", () => this.loadContacts()));
            this.loadContacts();
        }
        return () => unlisten.forEach((f) => f());
    }

    private loadContacts() {
        getContacts().then((c) => (this.contacts = c), this.fail);
    }

    // shortcut: history and config are re-read on every state event (both small and local); add a dedicated event if BLF traffic makes this noticeable.
    private apply(s: AppState) {
        this.app = s;
        setLocale(s.locale);
        const at = s.ended?.atMs ?? null;
        if (this.endedAt !== undefined && at !== null && at !== this.endedAt) {
            this.ended = s.ended;
            // By atMs: `this.ended` reads back as a reactive proxy, never === the raw object.
            setTimeout(() => this.ended?.atMs === at && (this.ended = null), ENDED_MS);
        }
        this.endedAt = at;
        // The panel belongs to one call: close it when that call is no longer the current one (ended, or replaced by the waiting call).
        if (this.transfer && this.transfer.call !== s.calls[0]?.call) this.transfer = null;
        getHistory().then((h) => (this.history = h), this.fail);
        this.reloadConfig();
    }

    /** Also called after `save_settings`, which emits no `state` event. Resolves to the config, or undefined on failure (shown on the error line). */
    reloadConfig() {
        return getConfig().then((c) => {
            // Callbacks run one at a time: only the first answer to arrive sees `loaded` false, so the first-launch form opens once.
            const first = !this.loaded;
            this.loaded = true;
            this.config = c;
            const keys = c.accounts.map((a) => a.key).join("\n");
            if (view === "main" && keys !== this.contactKeys) {
                // The first config only records the keys: init() reads the contacts.
                if (this.contactKeys !== null) this.loadContacts();
                this.contactKeys = keys;
            }
            // First launch with no account: the main window opens the settings window on Comptes, which opens the form.
            if (first && !c.accounts.length) {
                if (view === "main") openWindow("accounts").catch(this.fail);
                else if (view === "settings" && this.section === "accounts" && !this.form) this.editAccount();
            }
            return c;
        }, this.fail);
    }

    /** Opens ContactForm on a new contact of the picked account filled with `c`, on the Contacts tab. */
    editContact(c: Partial<Contact> = {}) {
        this.error = null;
        this.contact = { id: "", key: this.account?.key ?? "", name: "", company: "", internal: "", landline: "", mobile: "", ...c };
        this.tab = "contacts";
    }

    /** Opens AccountForm on a copy of `a`, or on a new account. */
    editAccount(a?: Account) {
        this.error = null;
        this.form = a
            ? { ...a, hotkeys: a.hotkeys.map((e) => ({ ...e })), directories: [...a.directories] }
            : { key: "", displayName: "", extension: "", authUser: null, server: "", pickupPrefix: "**", voicemailNumber: "*97", hotkeys: [], isDefault: false, directories: [] };
    }

    /** Opens DirectoryForm on a copy of `d`, or on a new directory. */
    editDirectory(d?: Directory) {
        this.error = null;
        this.directory = d ? { ...d } : { id: "", name: "", kind: "exchange", server: "", username: null, folders: [] };
    }

    toggleKeypad() {
        this.keypad = !this.keypad;
        localStorage.setItem("keypad", this.keypad ? "shown" : "hidden");
    }

    /** Signed update found on GitHub at startup, shown as a banner until "Plus tard". */
    update: Update | null = null;

    /** One check on start, every error (offline, timeout) silent. */
    async checkUpdate() {
        const u = await check({ timeout: 10000 }).catch(() => null);
        // Raw: Update keeps its resource id in a private field, which a reactive proxy cannot reach.
        this.update = u && markRaw(u);
    }

    // Arrow function passed around as a callback: it goes through the reactive `store`, `this` would be the raw object.
    fail = (e: unknown) => {
        store.error = String(e);
    };

    /** Subscription state of a hotkey target (blf and code kinds) on an account. */
    blfState(key: string, target: string): BlfState {
        return this.app.blf.find((b) => b.key === key && b.extension === target)?.state ?? "unknown";
    }

    /** Runs a command, clearing the previous error and showing a new one. */
    run(p: Promise<unknown>) {
        this.error = null;
        p.catch(this.fail);
    }
}

// Getters are plain getters on the reactive proxy (recomputed on read, still tracked). Cast: the unwrapped type drops the private members.
export const store = reactive(new Store()) as Store;
