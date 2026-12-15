import { createI18n } from "vue-i18n";
import en from "../locales/en.json";
import fr from "../locales/fr.json";

/** Dotted paths of every text in the catalog: a missing or misspelled key is a vue-tsc error (vue-i18n's own `t` accepts any string). */
type Keys<T, P extends string = ""> = { [K in keyof T & string]: T[K] extends string ? `${P}${K}` : Keys<T[K], `${P}${K}.`> }[keyof T & string];
export type MessageKey = Keys<typeof fr>;

// The locale comes from Rust in each `state` event (resolved from the language setting, src-tauri/src/i18n.rs, which reads the same catalogs).
export const i18n = createI18n({ legacy: false, locale: "en", fallbackLocale: "en", messages: { en, fr } });

export function setLocale(locale: string) {
    if (locale !== "en" && locale !== "fr") return;
    i18n.global.locale.value = locale;
    document.documentElement.lang = locale;
}

/** Translated text of `key`, with `{name}` placeholders filled from `named`; `plural` picks a form of "zero | one | many" texts. */
export const t = (key: MessageKey, named: Record<string, unknown> = {}, plural?: number) => (plural === undefined ? i18n.global.t(key, named) : i18n.global.t(key, named, plural));
