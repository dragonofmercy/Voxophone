import { listen } from "@tauri-apps/api/event";
import { getConfig, getHistory, getState } from "./api";
import type { AppState, Config, HistoryEntry } from "./types";

/** Label of a call or history entry: name, else number, never a host. */
export const who = (c: { name: string; remote: string }) => c.name || c.remote || "Inconnu";

class Store {
  app = $state<AppState>({ accounts: [], calls: [], blf: [], waiting: null });
  config = $state<Config>({ accounts: [], settings: { autostart: false, capture: null, playback: null, sipPort: 0 } });
  history = $state<HistoryEntry[]>([]);
  /** Last failed command, shown under the account bar until the next action. */
  error = $state<string | null>(null);
  /** Transfer panel open for the current call, with its target field. */
  transfer = $state<{ target: string } | null>(null);

  get call() {
    return this.app.calls[0] ?? null;
  }

  async init() {
    await listen<AppState>("state", (e) => this.apply(e.payload));
    this.apply(await getState());
  }

  // shortcut: history and config are re-read on every state event (both small and local); add a dedicated event if BLF traffic makes this noticeable.
  private apply(s: AppState) {
    this.app = s;
    if (!s.calls.length) this.transfer = null;
    getHistory().then((h) => (this.history = h), this.fail);
    getConfig().then((c) => (this.config = c), this.fail);
  }

  fail = (e: unknown) => {
    this.error = String(e);
  };

  /** Runs a command, clearing the previous error and showing a new one. */
  run(p: Promise<unknown>) {
    this.error = null;
    p.catch(this.fail);
  }

  /** BLF label from the account's "ext|name" entries (trimmed like app.rs bare_extensions). */
  blfName(key: string, ext: string) {
    const entry = this.config.accounts.find((a) => a.key === key)?.blf.find((b) => b.split("|")[0].trim() === ext);
    return entry?.split("|")[1]?.trim() ?? "";
  }
}

export const store = new Store();
