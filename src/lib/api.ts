import { invoke } from "@tauri-apps/api/core";
import type { AppState, Config, HistoryEntry } from "./types";

// Commands from src-tauri/src/commands.rs. Rejections carry a French message.
export const getState = () => invoke<AppState>("get_state");
export const getConfig = () => invoke<Config>("get_config");
export const getHistory = () => invoke<HistoryEntry[]>("get_history");
export const setDefaultAccount = (key: string) => invoke<void>("set_default_account", { key });
export const dial = (key: string | null, input: string) => invoke<void>("dial", { key, input });
export const pickup = (key: string, extension: string) => invoke<void>("pickup", { key, extension });
export const answer = (call: number) => invoke<void>("answer", { call });
export const hangup = (call: number) => invoke<void>("hangup", { call });
export const hold = (call: number, on: boolean) => invoke<void>("hold", { call, on });
export const mute = (call: number, on: boolean) => invoke<void>("mute", { call, on });
export const dtmf = (call: number, digits: string) => invoke<void>("dtmf", { call, digits });
export const blindTransfer = (call: number, target: string) => invoke<void>("blind_transfer", { call, target });
export const completeAttended = (held: number, consult: number) => invoke<void>("complete_attended", { held, consult });
