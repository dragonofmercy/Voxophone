<script setup lang="ts">
import { ChevronDown, ChevronUp, Plus, X } from "@lucide/vue";
import { ref } from "vue";
import { t } from "../lib/i18n";
import Button from "./ui/Button.vue";
import ErrorMessage from "./ui/ErrorMessage.vue";
import Input from "./ui/Input.vue";

// shortcut: the name is stored inline as "<ext>|<name>"; move to a struct if more fields come.
// Edited in place: the array belongs to the account form's copy.
const blf = defineModel<string[]>("blf", { required: true });

const ext = ref("");
const name = ref("");
const error = ref("");

const extOf = (entry: string) => entry.split("|")[0].trim();
const nameOf = (entry: string) => entry.split("|")[1]?.trim() ?? "";

function add() {
    const e = ext.value.trim();
    // A "|" in the name would cut it at the next read.
    const n = name.value.trim().replaceAll("|", " ");
    if (!/^\d+$/.test(e)) error.value = t("blf.editor.digitsOnly");
    else if (blf.value.some((b) => extOf(b) === e)) error.value = t("blf.editor.duplicate", { extension: e });
    else {
        blf.value.push(n ? `${e}|${n}` : e);
        ext.value = name.value = error.value = "";
    }
}

function move(i: number, by: number) {
    const list = blf.value;
    [list[i], list[i + by]] = [list[i + by], list[i]];
}

// Enter in the fields adds the line instead of submitting the account form.
function enter(e: KeyboardEvent) {
    if (e.key === "Enter") {
        e.preventDefault();
        add();
    }
}
</script>

<template>
    <div class="flex flex-col gap-1">
        <div v-for="(entry, i) in blf" :key="i" class="flex items-center gap-1">
            <span class="min-w-0 flex-1 truncate"
                ><strong>{{ extOf(entry) }}</strong> {{ nameOf(entry) }}</span
            >
            <Button size="sm" :disabled="i === 0" :aria-label="t('blf.editor.moveUpItem', { extension: extOf(entry) })" :title="t('blf.editor.moveUp')" @click="move(i, -1)"><ChevronUp :size="14" aria-hidden="true" /></Button>
            <Button size="sm" :disabled="i === blf.length - 1" :aria-label="t('blf.editor.moveDownItem', { extension: extOf(entry) })" :title="t('blf.editor.moveDown')" @click="move(i, 1)"><ChevronDown :size="14" aria-hidden="true" /></Button>
            <Button variant="danger" size="sm" :aria-label="t('blf.editor.removeItem', { extension: extOf(entry) })" :title="t('blf.editor.remove')" @click="blf.splice(i, 1)"><X :size="14" aria-hidden="true" /></Button>
        </div>
        <p v-if="!blf.length" class="m-0 text-muted">{{ t("blf.editor.empty") }}</p>
        <div class="flex items-center gap-1">
            <Input v-model="ext" class="w-17.5" :placeholder="t('common.extension')" :aria-label="t('blf.editor.extensionLabel')" inputmode="numeric" autocomplete="off" @keydown="enter" />
            <Input v-model="name" class="min-w-0 flex-1" :placeholder="t('blf.editor.namePlaceholder')" :aria-label="t('blf.editor.nameLabel')" autocomplete="off" @keydown="enter" />
            <Button size="tight" :disabled="!ext.trim()" :aria-label="t('blf.editor.addLabel')" :title="t('blf.editor.add')" @click="add"><Plus :size="14" aria-hidden="true" /></Button>
        </div>
        <ErrorMessage v-if="error" class="mt-2.5">{{ error }}</ErrorMessage>
    </div>
</template>
