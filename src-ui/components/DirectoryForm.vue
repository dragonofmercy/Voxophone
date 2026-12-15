<script setup lang="ts">
import { FolderSearch } from "@lucide/vue";
import { computed, nextTick, onUnmounted, reactive, ref, useTemplateRef, watch } from "vue";
import { directoryFolders, saveDirectory } from "../lib/api";
import { t } from "../lib/i18n";
import { store } from "../lib/state";
import type { Directory, DirectoryFolder } from "../lib/types";
import Alert from "./ui/Alert.vue";
import Button from "./ui/Button.vue";
import Card from "./ui/Card.vue";
import Checkbox from "./ui/Checkbox.vue";
import FieldLabel from "./ui/FieldLabel.vue";
import Input from "./ui/Input.vue";
import Select from "./ui/Select.vue";
import SettingsPane from "./ui/SettingsPane.vue";

// store.directory is already a copy: edits stay local until saved. Its folders stay the saved ones.
const d = store.directory!;
const hasPassword = d.username !== null;

const signIn = ref(hasPassword ? "credentials" : "session");
const username = ref(d.username ?? "");
// Never prefilled, never logged: blank on edit keeps the stored password.
const password = ref("");

/** Folders of the last load, null before it. */
const loaded = ref<DirectoryFolder[] | null>(null);
const folders = computed(() => loaded.value ?? d.folders);
/** Ids ticked; those of folders no longer shown are not saved. */
const ticked = reactive(new Set(d.folders.map((f) => f.id)));

const loading = ref(false);
const error = ref("");
const alert = useTemplateRef("alert");
let saving = false;
let closed = false;
onUnmounted(() => (closed = true));

/** Raised by each load and each change of the server or the sign-in: an answer to an older one is ignored. */
let request = 0;
watch(
    [() => d.server, signIn, username, password],
    () => {
        request++;
        loading.value = false;
        loaded.value = null;
        error.value = "";
    },
    { flush: "sync" },
);

const close = () => (store.directory = null);

function fail(e: unknown) {
    // The form was closed meanwhile: the error shows on the list.
    if (closed) return store.fail(e);
    error.value = String(e);
    nextTick(() => alert.value?.$el.scrollIntoView({ block: "nearest" }));
}

/** The directory as typed; Rust trims and checks it. */
const typed = (): Directory => ({ ...d, username: signIn.value === "session" ? null : username.value, folders: folders.value.filter((f) => ticked.has(f.id)) });

/** Null keeps the stored one; the session has none, even when one was typed before switching. */
const typedPassword = () => (signIn.value === "session" ? null : password.value || null);

function load() {
    if (loading.value) return;
    const sent = ++request;
    const current = () => sent === request && !closed;
    loading.value = true;
    error.value = "";
    directoryFolders(typed(), typedPassword())
        .then(
            (list) => current() && (loaded.value = list),
            (e) => current() && fail(e),
        )
        .finally(() => current() && (loading.value = false));
}

function submit() {
    // Enter pressed twice would add the directory twice.
    if (saving) return;
    saving = true;
    error.value = "";
    saveDirectory(typed(), typedPassword())
        // Another form may have been opened meanwhile.
        .then(() => store.directory === d && close(), fail)
        .finally(() => (saving = false));
}
</script>

<template>
    <!-- Replaces the Annuaires pane content. -->
    <SettingsPane :title="d.id ? t('directoryForm.titleEdit') : t('directoryForm.titleNew')" :back-label="t('common.back')" @back="close" @keydown.esc="close">
        <form novalidate @submit.prevent="submit">
            <Card>
                <div class="mb-6 flex flex-col space-y-4">
                    <div class="grid grid-cols-2 gap-4">
                        <label>
                            <FieldLabel>{{ t("directoryForm.name") }}</FieldLabel>
                            <Input v-model="d.name" class="w-full" autocomplete="off" required />
                        </label>
                        <div>
                            <FieldLabel>{{ t("directoryForm.kind") }}</FieldLabel>
                            <Select v-model="d.kind" :options="[{ value: 'exchange', label: t('directoryForm.exchange') }]" :label="t('directoryForm.kind')" />
                        </div>
                        <label>
                            <FieldLabel>{{ t("directoryForm.server") }}</FieldLabel>
                            <Input v-model="d.server" class="w-full" :placeholder="t('directoryForm.serverPlaceholder')" autocomplete="off" required />
                        </label>
                        <div>
                            <FieldLabel>{{ t("directoryForm.signIn") }}</FieldLabel>
                            <Select
                                v-model="signIn"
                                :options="[
                                    { value: 'session', label: t('directoryForm.session') },
                                    { value: 'credentials', label: t('directoryForm.credentials') },
                                ]"
                                :label="t('directoryForm.signIn')"
                            />
                        </div>
                        <template v-if="signIn === 'credentials'">
                            <label>
                                <FieldLabel>{{ t("directoryForm.username") }}</FieldLabel>
                                <Input v-model="username" class="w-full" autocomplete="off" required />
                            </label>
                            <label>
                                <FieldLabel>{{ t("directoryForm.password") }}</FieldLabel>
                                <Input v-model="password" class="w-full" type="password" :placeholder="hasPassword ? t('directoryForm.passwordUnchanged') : ''" autocomplete="new-password" :required="!hasPassword" />
                            </label>
                        </template>
                    </div>

                    <div role="group" :aria-label="t('directoryForm.folders')" class="flex flex-col gap-2">
                        <FieldLabel class="mb-0">{{ t("directoryForm.folders") }}</FieldLabel>
                        <div class="flex items-center gap-3">
                            <Button :disabled="!d.server.trim()" @click="load"><FolderSearch :size="16" aria-hidden="true" />{{ t("directoryForm.loadFolders") }}</Button>
                            <span role="status" class="text-sm text-muted">{{ loading ? t("directoryForm.loading") : loaded?.length === 0 ? t("directoryForm.noFolders") : "" }}</span>
                        </div>
                        <Checkbox v-for="f in folders" :key="f.id" :model-value="ticked.has(f.id)" @update:model-value="(on: boolean) => (on ? ticked.add(f.id) : ticked.delete(f.id))">
                            <span>{{ f.path }}</span>
                            <span v-if="f.count !== undefined" class="flex-none text-sm text-muted">{{ t("directoryForm.items", { count: f.count }, f.count) }}</span>
                        </Checkbox>
                    </div>
                    <Alert v-if="error" ref="alert" variant="error">{{ error }}</Alert>
                </div>
                <div class="flex justify-between gap-2">
                    <Button @click="close">{{ t("common.back") }}</Button>
                    <Button type="submit" variant="primary">{{ t("common.save") }}</Button>
                </div>
            </Card>
        </form>
    </SettingsPane>
</template>
