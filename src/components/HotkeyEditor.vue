<script setup lang="ts">
import { GripVertical, Lightbulb, Phone, Plus, X, Zap } from "@lucide/vue";
import { computed, nextTick, ref } from "vue";
import { t } from "../lib/i18n";
import type { Hotkey, HotkeyKind } from "../lib/types";
import Button from "./ui/Button.vue";
import ConfirmDialog from "./ui/ConfirmDialog.vue";
import Dialog from "./ui/Dialog.vue";
import ErrorMessage from "./ui/ErrorMessage.vue";
import FieldLabel from "./ui/FieldLabel.vue";
import Input from "./ui/Input.vue";
import SectionTitle from "./ui/SectionTitle.vue";
import Select from "./ui/Select.vue";
import Toggle from "./ui/Toggle.vue";
import LinkButton from "./ui/LinkButton.vue";

// The 4-column grid of the main window, edited in place (the array belongs to the account form's copy, saved with it).
// At rest it shows the used rows only (what the main window shows). A drag adds an empty row below, and one more each time the last empty row is hovered.
const hotkeys = defineModel<Hotkey[]>("hotkeys", { required: true });
const COLS = 4;

const extra = ref(0);
const rows = computed(() => (hotkeys.value.length ? Math.floor(Math.max(...hotkeys.value.map((e) => e.position)) / COLS) + 1 : 0) + extra.value);
const cells = computed(() => {
    const out: (Hotkey | undefined)[] = Array(rows.value * COLS).fill(undefined);
    for (const e of hotkeys.value) out[e.position] = e;
    return out;
});

// Onto an empty cell: moves there; onto another entry: swaps the two.
function moveTo(e: Hotkey, position: number) {
    const other = hotkeys.value.find((o) => o.position === position);
    if (other) other.position = e.position;
    e.position = position;
}

// Native drag and drop (the settings window has Tauri's file drop handler off, which would swallow it on Windows).
const dragged = ref<Hotkey | null>(null);
const over = ref<number | null>(null);
// Dragged by its grip; the drag image is the whole cell.
function start(ev: DragEvent, e: Hotkey) {
    dragged.value = e;
    // Deferred: changing the DOM inside dragstart can cancel the drag in Chromium.
    setTimeout(() => (extra.value = 1));
    const dt = ev.dataTransfer!;
    dt.effectAllowed = "move";
    dt.setData("text/plain", e.target || e.name);
    dt.setDragImage((ev.target as HTMLElement).closest("[data-position]")!, 12, 16);
}
function hover(i: number) {
    over.value = i;
    if (Math.floor(i / COLS) === rows.value - 1 && !hotkeys.value.some((e) => Math.floor(e.position / COLS) === rows.value - 1)) extra.value++;
}
function end() {
    dragged.value = over.value = null;
    extra.value = 0;
}
function drop(position: number) {
    if (dragged.value) moveTo(dragged.value, position);
    end();
}

// Keyboard: Enter edits (the mouse double-clicks), Alt + arrows moves the focused entry to the next cell (the mouse drags).
const STEP: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -COLS, ArrowDown: COLS };
const root = ref<HTMLElement | null>(null);
function key(ev: KeyboardEvent, e: Hotkey) {
    if (ev.key === "Enter") return void (ev.preventDefault(), edit(e));
    const step = STEP[ev.key];
    if (!ev.altKey || !step) return;
    ev.preventDefault();
    const to = e.position + step;
    const sameRow = Math.abs(step) !== 1 || Math.floor(to / COLS) === Math.floor(e.position / COLS);
    if (to < 0 || !sameRow) return;
    moveTo(e, to);
    nextTick(() => root.value?.querySelector<HTMLElement>(`[data-position="${to}"] [tabindex]`)?.focus());
}

const KIND_ICON = { blf: Phone, speedDial: Zap, code: Lightbulb, separator: null };
const KINDS: HotkeyKind[] = ["blf", "speedDial", "code", "separator"];
const kindOptions = KINDS.map((k) => ({ value: k, label: t(`hotkeys.kinds.${k}`) }));
const inCallOptions = [
    { value: "transfer", label: t("hotkeys.editor.inCallTransfer") },
    { value: "dtmf", label: t("hotkeys.editor.inCallDtmf") },
    { value: "none", label: t("hotkeys.editor.inCallNone") },
];
// Kinds with a dialog subscription (app.rs bare_extensions): one button per target among them.
const watched = (k: HotkeyKind) => k === "blf" || k === "code";

// Add (null target) or edit dialog. A new entry takes the first free cell.
const editing = ref<Hotkey | null>(null);
const open = ref(false);
const kind = ref<HotkeyKind>("blf");
const target = ref("");
const name = ref("");
const inCall = ref<Hotkey["inCall"]>("none");
const showTarget = ref(true);
const error = ref("");
function edit(e: Hotkey | null) {
    editing.value = e;
    kind.value = e?.kind ?? "blf";
    target.value = e?.target ?? "";
    name.value = e?.name ?? "";
    inCall.value = e?.inCall ?? "none";
    showTarget.value = e?.showTarget ?? true;
    error.value = "";
    open.value = true;
}
function check(k: HotkeyKind, x: string, n: string) {
    if (k === "separator") return n ? "" : t("hotkeys.editor.titleRequired");
    if (k === "blf" && !/^\d+$/.test(x)) return t("hotkeys.editor.digitsOnly");
    if (!/^[\d*#]+$/.test(x)) return t("hotkeys.editor.targetInvalid");
    if (watched(k) && hotkeys.value.some((b) => b !== editing.value && watched(b.kind) && b.target.trim() === x)) return t("hotkeys.editor.duplicate", { target: x });
    return "";
}
function saveEntry() {
    const k = kind.value;
    const x = k === "separator" ? "" : target.value.trim();
    const n = name.value.trim();
    error.value = check(k, x, n);
    if (error.value) return;
    const fields = { kind: k, target: x, name: n, inCall: inCall.value, showTarget: showTarget.value };
    if (editing.value) Object.assign(editing.value, fields);
    else {
        let position = 0;
        while (hotkeys.value.some((b) => b.position === position)) position++;
        hotkeys.value.push({ ...fields, position });
    }
    open.value = false;
}

const removing = ref<Hotkey | null>(null);
function remove() {
    hotkeys.value.splice(hotkeys.value.indexOf(removing.value!), 1);
    removing.value = null;
}
</script>

<template>
    <div ref="root" class="flex flex-col">
        <div class="flex justify-between items-start">
            <FieldLabel>{{ t("hotkeys.title") }}</FieldLabel>
            <LinkButton size="tight" @click="edit(null)">{{ t("hotkeys.editor.add") }}</LinkButton>
        </div>
        <div class="grid grid-cols-4 gap-1">
            <div
                v-for="(e, i) in cells"
                :key="i"
                :data-position="i"
                class="group relative h-8 rounded-md"
                :class="[e ? '' : 'border border-dashed', over === i ? 'outline-2 outline-accent' : '']"
                @dragover.prevent="hover(i)"
                @dragleave="over === i && (over = null)"
                @drop.prevent="drop(i)"
            >
                <template v-if="e">
                    <!-- Not a Button: a single click does nothing, so no hover colour. -->
                    <div
                        tabindex="0"
                        class="flex h-full min-w-0 items-center gap-1.5 rounded-md border bg-card pr-9 pl-1 font-semibold text-text focus-visible:border-accent/50 focus-visible:outline-none"
                        :aria-label="t('hotkeys.editor.cellLabel', { target: e.kind === 'separator' ? t('hotkeys.kinds.separator') : e.target, name: e.name, position: i + 1 })"
                        @dblclick="edit(e)"
                        @keydown="key($event, e)"
                    >
                        <span class="inline-flex flex-none cursor-grab text-muted active:cursor-grabbing" draggable="true" :title="t('hotkeys.editor.drag')" @dragstart="start($event, e)" @dragend="end"><GripVertical :size="14" aria-hidden="true" /></span>
                        <component :is="KIND_ICON[e.kind]" v-if="KIND_ICON[e.kind]" :size="14" class="flex-none text-muted" aria-hidden="true" />
                        <span v-if="e.kind === 'separator'" class="min-w-0 truncate text-2xs uppercase tracking-[0.06em] text-muted">{{ e.name }}</span>
                        <template v-else>
                            <span v-if="e.showTarget || !e.name">{{ e.target }}</span>
                            <span v-if="e.name" class="min-w-0 truncate" :class="{ 'text-muted': e.showTarget }">{{ e.name }}</span>
                        </template>
                    </div>
                    <Button
                        variant="ghost"
                        size="key"
                        class="absolute top-1.25 right-1 justify-center hover:enabled:bg-danger/10 hover:enabled:text-danger"
                        :aria-label="t('hotkeys.editor.removeItem', { target: e.target || e.name })"
                        :title="t('hotkeys.editor.remove')"
                        @click="removing = e"
                    >
                        <X :size="12" aria-hidden="true" />
                    </Button>
                </template>
            </div>
        </div>

        <!-- Teleported: a dialog form must not sit inside the account form. -->
        <Teleport to="body">
            <Dialog v-if="open" @cancel="open = false">
                <form class="flex flex-col gap-2.5" novalidate @submit.prevent="saveEntry">
                    <SectionTitle>{{ editing ? t("hotkeys.editor.editTitle") : t("hotkeys.editor.addTitle") }}</SectionTitle>
                    <div>
                        <FieldLabel>{{ t("hotkeys.editor.kind") }}</FieldLabel>
                        <Select v-model="kind" :options="kindOptions" :label="t('hotkeys.editor.kind')" />
                    </div>
                    <label>
                        <FieldLabel>{{ kind === "separator" ? t("hotkeys.editor.title") : t("hotkeys.editor.label") }}</FieldLabel>
                        <Input v-model="name" class="w-full" :placeholder="kind === 'separator' ? '' : t('hotkeys.editor.namePlaceholder')" autocomplete="off" :required="kind === 'separator'" />
                    </label>
                    <div class="grid grid-cols-2 gap-4" v-if="kind !== 'separator'">
                        <label>
                            <FieldLabel>{{ kind === "blf" ? t("common.extension") : t("hotkeys.editor.target") }}</FieldLabel>
                            <Input v-model="target" class="w-full" :inputmode="kind === 'blf' ? 'numeric' : 'text'" autocomplete="off" autofocus required />
                        </label>
                        <div>
                            <FieldLabel>{{ t("hotkeys.editor.showTarget") }}</FieldLabel>
                            <Toggle v-model="showTarget" class="w-full" :label="t('hotkeys.editor.showTarget')" :on="t('common.yes')" :off="t('common.no')" />
                        </div>
                    </div>
                    <div v-if="kind === 'speedDial'">
                        <FieldLabel>{{ t("hotkeys.editor.inCall") }}</FieldLabel>
                        <Select v-model="inCall" :options="inCallOptions" :label="t('hotkeys.editor.inCall')" />
                    </div>
                    <ErrorMessage v-if="error">{{ error }}</ErrorMessage>
                    <div class="mt-4 flex justify-between gap-2">
                        <Button @click="open = false">{{ t("common.cancel") }}</Button>
                        <Button type="submit" variant="primary">{{ t("common.save") }}</Button>
                    </div>
                </form>
            </Dialog>
            <ConfirmDialog
                v-if="removing"
                :title="t('hotkeys.editor.removeTitle')"
                :message="t('hotkeys.editor.removeMessage', { target: removing.target || removing.name })"
                :confirm-label="t('hotkeys.editor.remove')"
                @confirm="remove"
                @cancel="removing = null"
            />
        </Teleport>
    </div>
</template>
