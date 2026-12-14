<script setup lang="ts">
import { ref, toRaw } from "vue";
import { saveAccount } from "../lib/api";
import { t } from "../lib/i18n";
import { store } from "../lib/state";
import HotkeyEditor from "./hotkeys/HotkeyEditor.vue";
import Button from "./ui/Button.vue";
import FieldLabel from "./ui/FieldLabel.vue";
import Input from "./ui/Input.vue";
import SettingsPane from "./ui/SettingsPane.vue";
import Card from "./ui/Card.vue";
import Checkbox from "./ui/Checkbox.vue";
import Collapse from "./ui/Collapse.vue";
import Alert from "./ui/Alert.vue";

// store.form is already a copy: edits stay local until saved.
const a = store.form!;
const isNew = !a.key;

const auth = ref(a.authUser ?? "");
// Never prefilled, never logged: blank on edit keeps the stored password.
const password = ref("");

function tick(id: string, on: boolean) {
    a.directories = on ? [...a.directories, id] : a.directories.filter((d) => d !== id);
}

function close() {
    store.error = null;
    store.form = null;
}

function check() {
    if (!/^\d+$/.test(a.extension.trim())) return t("accountForm.errors.extension");
    if (isNew && !password.value) return t("accountForm.errors.password");
    if (!a.server.trim()) return t("accountForm.errors.server");
    if (!a.pickupPrefix.trim()) return t("accountForm.errors.pickupPrefix");
    if (!a.voicemailNumber.trim()) return t("accountForm.errors.voicemailNumber");
    return null;
}

function submit() {
    store.error = check();
    if (store.error) return;
    const account = {
        ...toRaw(a),
        displayName: a.displayName.trim(),
        extension: a.extension.trim(),
        authUser: auth.value.trim() || null,
        server: a.server.trim(),
        pickupPrefix: a.pickupPrefix.trim(),
        voicemailNumber: a.voicemailNumber.trim(),
    };
    const before = new Set(store.config.accounts.map((x) => x.key));
    saveAccount(account, password.value || null).then(close, (err) => {
        store.fail(err);
        // A new account can be saved even though its password was not: switch the form to it, so a retry updates it instead of adding a duplicate.
        if (isNew)
            store.reloadConfig().then((c) => {
                const added = c?.accounts.find((x) => !before.has(x.key));
                if (added) a.key = added.key;
                store.fail(err);
            });
    });
}
</script>

<template>
    <!-- Replaces the Comptes pane content. -->
    <SettingsPane :title="isNew ? t('accountForm.titleNew') : t('accountForm.titleEdit')" :back-label="t('common.back')" @back="close" @keydown.esc="close">
        <form novalidate @submit.prevent="submit">
            <Card>
                <div class="flex flex-col space-y-4 mb-6">
                    <div class="grid grid-cols-2 gap-4">
                        <label>
                            <FieldLabel>{{ t("accountForm.server") }}</FieldLabel>
                            <Input v-model="a.server" class="w-full" autocomplete="off" required />
                        </label>
                        <label>
                            <FieldLabel>{{ t("accountForm.displayName") }}</FieldLabel>
                            <Input v-model="a.displayName" class="w-full" autocomplete="off" />
                        </label>
                        <label>
                            <FieldLabel>{{ t("common.extension") }}</FieldLabel>
                            <Input v-model="a.extension" class="w-full" inputmode="numeric" autocomplete="off" required />
                        </label>
                        <label>
                            <FieldLabel>{{ t("accountForm.password") }}</FieldLabel>
                            <Input v-model="password" class="w-full" type="password" :placeholder="isNew ? '' : t('accountForm.passwordUnchanged')" autocomplete="new-password" :required="isNew" />
                        </label>
                    </div>

                    <Collapse :title="t('accountForm.advanced')">
                        <div class="grid grid-cols-2 gap-4">
                            <label>
                                <FieldLabel>{{ t("accountForm.authUser") }}</FieldLabel>
                                <Input v-model="auth" class="w-full" :placeholder="a.extension.trim() || t('common.extension')" autocomplete="off" />
                            </label>
                            <label>
                                <FieldLabel>{{ t("accountForm.pickupPrefix") }}</FieldLabel>
                                <Input v-model="a.pickupPrefix" class="w-full" autocomplete="off" required />
                            </label>
                            <label>
                                <FieldLabel>{{ t("accountForm.voicemailNumber") }}</FieldLabel>
                                <Input v-model="a.voicemailNumber" class="w-full" autocomplete="off" required />
                            </label>
                        </div>
                    </Collapse>
                    <HotkeyEditor v-model:hotkeys="a.hotkeys" />
                    <div v-if="store.config.directories.length" role="group" :aria-label="t('accountForm.directories')" class="flex flex-col gap-2">
                        <FieldLabel class="mb-0">{{ t("accountForm.directories") }}</FieldLabel>
                        <!-- Shared phonebook: all shown ticked, the account keeps its own ticks. -->
                        <p v-if="!store.config.settings.phonebookPerAccount" class="m-0 text-sm text-muted">{{ t("accountForm.directoriesShared") }}</p>
                        <Checkbox
                            v-for="d in store.config.directories"
                            :key="d.id"
                            :model-value="!store.config.settings.phonebookPerAccount || a.directories.includes(d.id)"
                            :disabled="!store.config.settings.phonebookPerAccount"
                            @update:model-value="(on: boolean) => tick(d.id, on)"
                            >{{ d.name }}</Checkbox
                        >
                    </div>
                    <Alert variant="error" v-if="store.error">{{ store.error }}</Alert>
                </div>
                <div class="flex justify-between gap-2">
                    <Button @click="close">{{ t("common.back") }}</Button>
                    <Button type="submit" variant="primary">{{ t("common.save") }}</Button>
                </div>
            </Card>
        </form>
    </SettingsPane>
</template>
