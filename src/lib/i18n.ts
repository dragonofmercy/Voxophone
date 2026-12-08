import { createI18n } from "vue-i18n";
import fr from "../locales/fr.json";

/** Dotted paths of every text in the catalog: a missing or misspelled key is a vue-tsc error (vue-i18n's own `t` accepts any string). */
type Keys<T, P extends string = ""> = { [K in keyof T & string]: T[K] extends string ? `${P}${K}` : Keys<T[K], `${P}${K}.`> }[keyof T & string];
export type MessageKey = Keys<typeof fr>;

// Only French for now: a language setting comes later, this is the one place the frontend picks the locale. Rust reads the same catalog (src-tauri/src/i18n.rs).
export const i18n = createI18n({ legacy: false, locale: "fr", fallbackLocale: "fr", messages: { fr } });

/** Translated text of `key`, with `{name}` placeholders filled from `named`; `plural` picks a form of "zero | one | many" texts. */
export const t = (key: MessageKey, named: Record<string, unknown> = {}, plural?: number) => (plural === undefined ? i18n.global.t(key, named) : i18n.global.t(key, named, plural));
