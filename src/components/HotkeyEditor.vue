<script setup lang="ts">
import { GripVertical, Plus, X } from "@lucide/vue";
import { computed, nextTick, ref } from "vue";
import { t } from "../lib/i18n";
import type { Hotkey } from "../lib/types";
import Button from "./ui/Button.vue";
import ConfirmDialog from "./ui/ConfirmDialog.vue";
import Dialog from "./ui/Dialog.vue";
import ErrorMessage from "./ui/ErrorMessage.vue";
import FieldLabel from "./ui/FieldLabel.vue";
import Input from "./ui/Input.vue";
import SectionTitle from "./ui/SectionTitle.vue";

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
    dt.setData("text/plain", e.extension);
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

// Add (null target) or edit dialog. A new entry takes the first free cell.
const editing = ref<Hotkey | null>(null);
const open = ref(false);
const ext = ref("");
const name = ref("");
const error = ref("");
function edit(e: Hotkey | null) {
    editing.value = e;
    ext.value = e?.extension ?? "";
    name.value = e?.name ?? "";
    error.value = "";
    open.value = true;
}
function saveEntry() {
    const x = ext.value.trim();
    const n = name.value.trim();
    if (!/^\d+$/.test(x)) return void (error.value = t("hotkeys.editor.digitsOnly"));
    if (hotkeys.value.some((b) => b !== editing.value && b.extension.trim() === x)) return void (error.value = t("hotkeys.editor.duplicate", { extension: x }));
    if (editing.value) Object.assign(editing.value, { extension: x, name: n });
    else {
        let position = 0;
        while (hotkeys.value.some((b) => b.position === position)) position++;
        hotkeys.value.push({ extension: x, name: n, position });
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
    <div ref="root" class="flex flex-col gap-2">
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
                        :aria-label="t('hotkeys.editor.cellLabel', { extension: e.extension, name: e.name, position: i + 1 })"
                        @dblclick="edit(e)"
                        @keydown="key($event, e)"
                    >
                        <span class="inline-flex flex-none cursor-grab text-muted active:cursor-grabbing" draggable="true" :title="t('hotkeys.editor.drag')" @dragstart="start($event, e)" @dragend="end"><GripVertical :size="14" aria-hidden="true" /></span>
                        <span>{{ e.extension }}</span>
                        <span v-if="e.name" class="min-w-0 truncate text-muted">{{ e.name }}</span>
                    </div>
                    <Button
                        variant="ghost"
                        size="key"
                        class="absolute top-1.25 right-1 justify-center hover:enabled:bg-danger/10 hover:enabled:text-danger"
                        :aria-label="t('hotkeys.editor.removeItem', { extension: e.extension })"
                        :title="t('hotkeys.editor.remove')"
                        @click="removing = e"
                    >
                        <X :size="12" aria-hidden="true" />
                    </Button>
                </template>
            </div>
        </div>
        <div>
            <Button size="sm" @click="edit(null)"><Plus :size="14" aria-hidden="true" />{{ t("hotkeys.editor.add") }}</Button>
        </div>

        <!-- Teleported: a dialog form must not sit inside the account form. -->
        <Teleport to="body">
            <Dialog v-if="open" @cancel="open = false">
                <form class="flex flex-col gap-2.5" novalidate @submit.prevent="saveEntry">
                    <SectionTitle>{{ editing ? t("hotkeys.editor.editTitle") : t("hotkeys.editor.addTitle") }}</SectionTitle>
                    <label>
                        <FieldLabel>{{ t("common.extension") }}</FieldLabel>
                        <Input v-model="ext" class="w-full" inputmode="numeric" autocomplete="off" autofocus required />
                    </label>
                    <label>
                        <FieldLabel>{{ t("hotkeys.editor.name") }}</FieldLabel>
                        <Input v-model="name" class="w-full" :placeholder="t('hotkeys.editor.namePlaceholder')" autocomplete="off" />
                    </label>
                    <ErrorMessage v-if="error">{{ error }}</ErrorMessage>
                    <div class="mt-1 flex justify-end gap-2">
                        <Button @click="open = false">{{ t("common.cancel") }}</Button>
                        <Button type="submit" variant="primary">{{ t("common.save") }}</Button>
                    </div>
                </form>
            </Dialog>
            <ConfirmDialog v-if="removing" :title="t('hotkeys.editor.removeTitle')" :message="t('hotkeys.editor.removeMessage', { extension: removing.extension })" :confirm-label="t('hotkeys.editor.remove')" @confirm="remove" @cancel="removing = null" />
        </Teleport>
    </div>
</template>
