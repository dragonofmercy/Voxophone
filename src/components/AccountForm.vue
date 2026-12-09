<script setup lang="ts">
import { ref, toRaw } from "vue";
import { saveAccount } from "../lib/api";
import { t } from "../lib/i18n";
import { store } from "../lib/state";
import HotkeyEditor from "./HotkeyEditor.vue";
import Button from "./ui/Button.vue";
import ErrorMessage from "./ui/ErrorMessage.vue";
import FieldLabel from "./ui/FieldLabel.vue";
import Input from "./ui/Input.vue";
import SectionTitle from "./ui/SectionTitle.vue";
import SettingsPane from "./ui/SettingsPane.vue";
import Card from "./ui/Card.vue";

// store.form is already a copy: edits stay local until saved.
const a = store.form!;
const isNew = !a.key;

const auth = ref(a.authUser ?? "");
// Never prefilled, never logged: blank on edit keeps the stored password.
const password = ref("");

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
        hotkeys: a.hotkeys.map((e) => ({ ...toRaw(e) })),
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
                <div class="flex flex-col space-y-4 mb-4">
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

                    <details class="group">
                        <summary class="cursor-pointer text-muted group-open:mb-2.5">{{ t("accountForm.advanced") }}</summary>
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
                    </details>
                    <section>
                        <SectionTitle>{{ t("hotkeys.title") }}</SectionTitle>
                        <HotkeyEditor v-model:hotkeys="a.hotkeys" />
                    </section>
                    <ErrorMessage v-if="store.error" class="selectable mt-2.5">{{ store.error }}</ErrorMessage>
                </div>
                <div class="flex justify-end gap-2">
                    <Button @click="close">{{ t("common.back") }}</Button>
                    <Button type="submit" variant="primary">{{ t("common.save") }}</Button>
                </div>
            </Card>
        </form>
    </SettingsPane>
</template>
