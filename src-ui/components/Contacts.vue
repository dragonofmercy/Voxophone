<script setup lang="ts">
import { BookUser, Briefcase, Copy, House, Library, Pencil, Phone, SearchX, Smartphone, Trash } from "@lucide/vue";
import { open } from "@tauri-apps/plugin-dialog";
import { computed, nextTick, ref, useTemplateRef, watch } from "vue";
import { deleteContacts, dial, importContacts } from "../lib/api";
import { activeDirectories, nameOf, numbers, search, visible } from "../lib/contacts";
import { t } from "../lib/i18n";
import { store } from "../lib/state";
import type { Contact, ImportResult } from "../lib/types";
import ContactForm from "./ContactForm.vue";
import { GUTTER, menuPoint, TD, TH } from "./list";
import Alert from "./ui/Alert.vue";
import ConfirmDialog from "./ui/ConfirmDialog.vue";
import ContextMenu, { type MenuItem } from "./ui/ContextMenu.vue";
import Input from "./ui/Input.vue";
import LinkButton from "./ui/LinkButton.vue";

// The address book (local contacts, editable) or the directories (read only), by tab.
const props = defineProps<{ tab: "contacts" | "directory" }>();
const local = props.tab === "contacts";

const COLS = ["", "w-40", "w-60"];
const KINDS = [
    { field: "home", icon: House },
    { field: "work", icon: Briefcase },
    { field: "mobile", icon: Smartphone },
] as const;

const query = ref("");
const field = useTemplateRef("field");
// shortcut: every row is rendered; render the visible rows only if phonebooks of several thousand contacts feel slow.
const all = computed(() => visible(store.account?.key ?? "").filter((c) => !c.directory === local));
const shown = computed(() => search(all.value, query.value));
// Named on each contact only when there are several to tell apart.
const directories = computed(() => activeDirectories(store.account?.key ?? ""));
const directoryName = (c: Contact) => (directories.value.length > 1 ? directories.value.find((d) => d.id === c.directory)?.name : undefined);

// Rows of the address book are selected as in the Windows Explorer (click, Ctrl, Shift, Ctrl+A), to delete several at once.
const selected = ref(new Set<string>());
/** Row a Shift+click extends from. */
let anchor = "";
/** Only rows still shown: a contact out of sight is never deleted. */
const picked = computed(() => shown.value.filter((c) => selected.value.has(c.id)));
function clearSelection() {
    selected.value = new Set();
    anchor = "";
}
function selectOnly(c: Contact) {
    selected.value = new Set([c.id]);
    anchor = c.id;
}
function toggle(c: Contact) {
    if (!selected.value.delete(c.id)) selected.value.add(c.id);
    anchor = c.id;
}
function click(e: MouseEvent, c: Contact) {
    if (!local) return;
    const from = shown.value.findIndex((x) => x.id === anchor);
    if (e.shiftKey && from >= 0) {
        const to = shown.value.indexOf(c);
        selected.value = new Set(shown.value.slice(Math.min(from, to), Math.max(from, to) + 1).map((x) => x.id));
        // mousedown is prevented with Shift (it would select the text in between), and the focus with it.
        (e.currentTarget as HTMLElement).focus();
    } else if (e.ctrlKey) toggle(c);
    else selectOnly(c);
}
function key(e: KeyboardEvent) {
    if (!local) return;
    if (e.ctrlKey && e.key.toLowerCase() === "a") selected.value = new Set(shown.value.map((c) => c.id));
    else if (e.key === "Escape") clearSelection();
    else return;
    e.preventDefault();
}
watch([query, () => store.tab, () => store.account?.key], clearSelection);

// Actions are in the right-click menu (also the Menu key or Shift+F10 on a focused row): those of the row, or of the selection it belongs to.
const menu = ref<{ contact: Contact; x: number; y: number } | null>(null);
function openMenu(e: MouseEvent, c: Contact) {
    if (local && !selected.value.has(c.id)) selectOnly(c);
    menu.value = { contact: c, ...menuPoint(e) };
}
function menuItems(c: Contact): MenuItem[] {
    if (picked.value.length > 1) return [{ label: t("common.remove"), icon: Trash, action: () => (removing.value = picked.value) }];
    // The same number can be in two fields: once in the menu, whose items are keyed by label.
    const unique = [...new Set(numbers(c))];
    /** Runs on the only number, or on the one picked in a submenu. */
    const onNumber = (action: (number: string) => void) => {
        if (unique.length < 2) return { action: () => action(unique[0]) };
        const children = unique.map((number) => {
            const kind = KINDS.find((k) => c[k.field] === number)!;
            return { label: number, title: t(`contacts.${kind.field}`), icon: kind.icon, action: () => action(number) };
        });
        return { children };
    };
    return [
        { label: t("recents.call"), icon: Phone, disabled: !!store.call || !store.account, ...onNumber((number) => store.run(dial(store.account!.key, number))) },
        { label: t("common.copy"), icon: Copy, ...onNumber((number) => store.run(navigator.clipboard.writeText(number))) },
        // Directories are read only.
        ...(c.directory
            ? []
            : [
                  { label: t("common.edit"), icon: Pencil, action: () => store.editContact(c) },
                  { label: t("common.remove"), icon: Trash, action: () => (removing.value = [c]) },
              ]),
    ];
}

const removing = ref<Contact[] | null>(null);
function remove() {
    const ids = removing.value!.map((c) => c.id);
    removing.value = null;
    store.run(deleteContacts(ids).then((list) => (store.contacts = list)));
}

// Counts of the last import, shown until the next action.
const imported = ref<Omit<ImportResult, "contacts"> | null>(null);
watch([query, menu, () => store.contact, () => store.tab, () => store.account?.key], () => (imported.value = null));

function pickFile() {
    const key = store.account!.key;
    imported.value = null;
    store.run(
        open({ multiple: false, directory: false, filters: [{ name: t("contacts.csvFiles"), extensions: ["csv", "txt"] }] }).then(async (path) => {
            if (typeof path !== "string") return;
            const { contacts, ...counts } = await importContacts(key, path);
            store.contacts = contacts;
            imported.value = counts;
        }),
    );
}

// The closed form took the focus with it: back to the list, unless the user is already elsewhere.
watch(
    () => store.contact,
    (c) => c || nextTick(() => document.activeElement === document.body && field.value?.$el.focus()),
);
</script>

<template>
    <section class="flex min-h-0 flex-1 flex-col gap-1.5">
        <ContactForm v-if="local && store.contact" />
        <!-- Not rendered behind another tab: the list would be filtered and drawn at each change of the contacts. -->
        <template v-else-if="store.tab === tab">
            <Input ref="field" v-model="query" type="search" class="h-7 flex-none px-2 text-sm" :placeholder="t('contacts.search')" :aria-label="t('contacts.search')" autocomplete="off" />
            <Alert v-if="imported" variant="success" class="flex-none px-2 py-1.5">{{ t("contacts.imported", imported) }}</Alert>
            <div class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-md border bg-card">
                <div :class="['flex-none overflow-y-hidden border-b', GUTTER]" aria-hidden="true">
                    <table class="w-full table-fixed border-collapse text-sm">
                        <colgroup>
                            <col v-for="(c, i) in COLS" :key="i" :class="c" />
                        </colgroup>
                        <thead>
                            <tr>
                                <th :class="TH">{{ t("contacts.name") }}</th>
                                <th :class="TH">{{ t("contacts.company") }}</th>
                                <th :class="TH">{{ t("contacts.numbers") }}</th>
                            </tr>
                        </thead>
                    </table>
                </div>
                <p v-if="!shown.length" class="m-0 flex min-h-0 flex-1 flex-col items-center justify-center gap-2 overflow-hidden bg-background text-dim">
                    <component :is="all.length ? SearchX : local ? BookUser : Library" :size="24" aria-hidden="true" />
                    {{ all.length ? t("contacts.noMatch") : local ? t("contacts.empty") : t("contacts.directoryEmpty") }}
                </p>
                <div v-else :class="['min-h-0 flex-1 overflow-y-auto bg-background', GUTTER]" @keydown="key">
                    <table class="w-full table-fixed border-collapse text-sm">
                        <colgroup>
                            <col v-for="(c, i) in COLS" :key="i" :class="c" />
                        </colgroup>
                        <!-- The visible header is the table above (hidden from screen readers); this one names the columns for them. -->
                        <thead class="sr-only">
                            <tr>
                                <th scope="col">{{ t("contacts.name") }}</th>
                                <th scope="col">{{ t("contacts.company") }}</th>
                                <th scope="col">{{ t("contacts.numbers") }}</th>
                            </tr>
                        </thead>
                        <tbody>
                            <tr
                                v-for="c in shown"
                                :key="c.id"
                                tabindex="0"
                                class="focus-visible:outline-none"
                                :class="selected.has(c.id) ? 'bg-accent/24 focus-visible:bg-accent/32' : ['hover:bg-accent/10 focus-visible:bg-accent/10', { 'bg-accent/10': menu?.contact === c }]"
                                :aria-selected="local ? selected.has(c.id) : undefined"
                                :aria-label="[nameOf(c), c.company, ...numbers(c), directoryName(c)].filter(Boolean).join(', ')"
                                @mousedown.shift.prevent
                                @click="click($event, c)"
                                @keydown.space.prevent="local && toggle(c)"
                                @contextmenu.prevent="openMenu($event, c)"
                            >
                                <td :class="[TD, 'font-medium text-text']">
                                    <div class="flex items-center gap-1.5">
                                        <span class="truncate">{{ nameOf(c) }}</span>
                                        <span v-if="directoryName(c)" class="inline-flex flex-none text-dim" :title="directoryName(c)"
                                            ><Library :size="14" aria-hidden="true" /><span class="sr-only">{{ directoryName(c) }}</span></span
                                        >
                                    </div>
                                </td>
                                <td :class="[TD, 'truncate text-muted']">{{ c.company }}</td>
                                <td :class="[TD, 'selectable truncate text-muted tabular-nums']">{{ numbers(c).join(", ") }}</td>
                            </tr>
                        </tbody>
                    </table>
                </div>
                <div class="flex h-7 flex-none items-center gap-4 border-t px-2 text-2xs text-muted">
                    <span class="mr-auto">{{ picked.length ? t("contacts.selected", { count: picked.length, total: shown.length }, picked.length) : t("contacts.count", { count: shown.length }, shown.length) }}</span>
                    <template v-if="local">
                        <LinkButton :disabled="!store.account" @click="pickFile">{{ t("contacts.import") }}</LinkButton>
                        <LinkButton :disabled="!store.account" @click="store.editContact()">{{ t("contacts.add") }}</LinkButton>
                    </template>
                </div>
            </div>
        </template>
        <ContextMenu
            v-if="menu"
            :key="`${menu.contact.id}-${menu.x}-${menu.y}`"
            :items="menuItems(menu.contact)"
            :x="menu.x"
            :y="menu.y"
            :label="picked.length > 1 ? t('contacts.selected', { count: picked.length, total: shown.length }, picked.length) : nameOf(menu.contact)"
            @close="menu = null"
        />
        <ConfirmDialog
            v-if="removing"
            :message="removing.length > 1 ? t('contacts.removeSeveral', { count: removing.length }) : t('contacts.removeConfirm', { name: nameOf(removing[0]) })"
            :confirm-label="t('common.remove')"
            @confirm="remove"
            @cancel="removing = null"
        />
    </section>
</template>
