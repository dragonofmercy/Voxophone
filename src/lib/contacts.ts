import { computed } from "vue";
import { i18n } from "./i18n";
import { store } from "./state";
import type { Contact, NamePart } from "./types";

/** Comparison key of a number, same as match_key of model/contacts.rs: any written form of a number gives the same key. */
export const matchKey = (number: string) => {
    const kept = number.replace(/[^0-9*#]/g, "");
    return kept.replace(/\D/g, "").length >= 9 ? kept.slice(-9) : kept;
};

/** Non-empty numbers of a contact, internal first. */
export const numbers = (c: Contact) => [c.internal, c.landline, c.mobile].filter(Boolean);

const startingWith = (c: Contact, part: NamePart) => (part === "first" ? `${c.firstName} ${c.lastName}` : `${c.lastName} ${c.firstName}`).trim();

/** Name of a contact as the setting writes it (Contact::name). */
export const nameOf = (c: Contact) => startingWith(c, store.config.settings.namesStartWith);

// Sorted once per list: sorting thousands of names at each keystroke is slow.
const sorted = computed(() => {
    const part = store.config.settings.sortNamesBy;
    return [...store.contacts].sort((a, b) => startingWith(a, part).localeCompare(startingWith(b, part), i18n.global.locale.value));
});

/** Contacts an account sees (Scope::sees): all when shared, else its own, those of a deleted account and of the ticked directories; sorted by name. */
export function visible(key: string): Contact[] {
    const keys = store.config.accounts.map((a) => a.key);
    const ticked = store.config.accounts.find((a) => a.key === key)?.directories ?? [];
    const perAccount = store.config.settings.phonebookPerAccount;
    return sorted.value.filter((c) => !perAccount || (c.directory ? ticked.includes(c.directory) : c.key === key || !keys.includes(c.key)));
}

/** Directories whose contacts an account sees: all when the address book is shared, else the ticked ones. */
export function activeDirectories(key: string) {
    const ticked = store.config.accounts.find((a) => a.key === key)?.directories ?? [];
    return store.config.directories.filter((d) => !store.config.settings.phonebookPerAccount || ticked.includes(d.id));
}

const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** Whether `number` holds the digits of `query`, typed in its national or international form (079 111 finds +41791112233). */
export function holds(number: string, query: string) {
    const digits = number.replace(/[^0-9*#+]/g, "");
    const typed = query.replace(/[^0-9*#+]/g, "");
    if (!typed) return false;
    const bare = typed.replace(/^(\+|00?)/, "");
    return digits.includes(typed) || matchKey(digits) === matchKey(typed) || (bare.replace(/\D/g, "").length >= 3 && digits.includes(bare));
}

/** Contacts holding every word of `query` in their name, company or numbers; a blank query gives all. */
export function search(contacts: Contact[], query: string): Contact[] {
    const words = fold(query).split(/\s+/).filter(Boolean);
    if (!words.length) return contacts;
    // A query with no letter is a number: also compared without separators (021 12 finds 0211234567).
    const plain = !/\p{L}/u.test(query);
    return contacts.filter((c) => {
        const text = fold([nameOf(c), c.company, ...numbers(c)].join(" "));
        return words.every((w) => text.includes(w)) || (plain && numbers(c).some((n) => holds(n, query)));
    });
}
