import { invoke } from "@tauri-apps/api/core";
import type { Account, AppState, AudioDevice, Config, Contact, Directory, DirectoryFolder, HistoryEntry, ImportResult, Settings } from "./types";

// Commands from src-tauri/src/commands.rs. Rejections carry a French message.
export const getState = () => invoke<AppState>("get_state");
export const getConfig = () => invoke<Config>("get_config");
export const getHistory = () => invoke<HistoryEntry[]>("get_history");
export const clearHistory = (key: string) => invoke<void>("clear_history", { key });
export const removeHistory = (atMs: number, remote: string) => invoke<void>("remove_history", { atMs, remote });
export const setDefaultAccount = (key: string) => invoke<void>("set_default_account", { key });
export const setAccountEnabled = (key: string, on: boolean) => invoke<void>("set_account_enabled", { key, on });
export const dial = (key: string | null, input: string) => invoke<void>("dial", { key, input });
export const voicemail = () => invoke<void>("voicemail");
export const pickup = (key: string, extension: string) => invoke<void>("pickup", { key, extension });
export const answer = (call: number) => invoke<void>("answer", { call });
export const hangup = (call: number) => invoke<void>("hangup", { call });
export const hold = (call: number, on: boolean) => invoke<void>("hold", { call, on });
export const mute = (call: number, on: boolean) => invoke<void>("mute", { call, on });
export const dtmf = (call: number, digits: string) => invoke<void>("dtmf", { call, digits });
/** Local DTMF feedback tone of a keypad key, in the call device. */
export const keyTone = (digit: string) => invoke<void>("key_tone", { digit });
export const blindTransfer = (call: number, target: string) => invoke<void>("blind_transfer", { call, target });
export const completeAttended = (held: number, consult: number) => invoke<void>("complete_attended", { held, consult });
export const saveAccount = (account: Account, password: string | null) => invoke<void>("save_account", { account, password });
export const deleteAccount = (key: string) => invoke<void>("delete_account", { key });
export const saveSettings = (settings: Settings) => invoke<void>("save_settings", { settings });
export const listAudioDevices = () => invoke<AudioDevice[]>("list_audio_devices");
export const testRing = () => invoke<void>("test_ring");
export const previewVolumes = (mic: number, speaker: number, ring: number) => invoke<void>("preview_volumes", { mic, speaker, ring });
export const stopRingTest = () => invoke<void>("stop_ring_test");
export const openWindow = (section: "general" | "accounts") => invoke<void>("open_window", { section });
export const getContacts = () => invoke<Contact[]>("get_contacts");
/** A blank id adds the contact. Like deleteContacts, resolves to the new list. */
export const saveContact = (contact: Contact) => invoke<Contact[]>("save_contact", { contact });
export const deleteContacts = (ids: string[]) => invoke<Contact[]>("delete_contacts", { ids });
export const importContacts = (key: string, path: string) => invoke<ImportResult>("import_contacts", { key, path });
/** Signs in to the server of the form and lists its folders. A null password stands for the stored one. */
export const directoryFolders = (directory: Directory, password: string | null) => invoke<DirectoryFolder[]>("directory_folders", { directory, password });
/** A blank id adds the directory. On an error nothing changed, unless the new password could not be stored after a change of server or user name. */
export const saveDirectory = (directory: Directory, password: string | null) => invoke<void>("save_directory", { directory, password });
export const deleteDirectory = (id: string) => invoke<void>("delete_directory", { id });
export const updateDirectory = (id: string) => invoke<void>("update_directory", { id });
