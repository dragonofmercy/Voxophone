<script setup lang="ts">
import { ArrowLeft } from "@lucide/vue";
import { ref, toRaw } from "vue";
import { saveAccount } from "../lib/api";
import { t } from "../lib/i18n";
import { store } from "../lib/state";
import BlfEditor from "./BlfEditor.vue";
import Button from "./ui/Button.vue";
import ErrorMessage from "./ui/ErrorMessage.vue";
import FieldLabel from "./ui/FieldLabel.vue";
import Input from "./ui/Input.vue";
import SectionTitle from "./ui/SectionTitle.vue";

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
    blf: [...a.blf],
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
  <!-- Replaces the Comptes pane content: form fields scroll, the header and the action bar stay put. -->
  <form class="flex h-full flex-col" novalidate @submit.prevent="submit" @keydown.esc="close">
    <div class="flex items-center gap-2 px-7.5 pt-7.5 pb-5">
      <Button variant="ghost" size="icon" class="border-transparent" :title="t('common.back')" :aria-label="t('common.back')" @click="close"><ArrowLeft :size="18" aria-hidden="true" /></Button>
      <h1 class="m-0 text-[22px] font-semibold">{{ isNew ? t("accountForm.titleNew") : t("accountForm.titleEdit") }}</h1>
    </div>
    <div class="flex min-h-0 flex-1 flex-col gap-2.5 overflow-y-auto px-7.5 pb-5">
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
      <label>
        <FieldLabel>{{ t("accountForm.server") }}</FieldLabel>
        <Input v-model="a.server" class="w-full" autocomplete="off" required />
      </label>
      <details class="group flex flex-col gap-2.5">
        <summary class="cursor-pointer text-muted group-open:mb-2.5">{{ t("accountForm.advanced") }}</summary>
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
      </details>
      <section class="mt-1">
        <SectionTitle>{{ t("accountForm.blf") }}</SectionTitle>
        <BlfEditor v-model:blf="a.blf" />
      </section>
    </div>
    <div class="flex flex-none items-center gap-2 border-t border-line px-7.5 py-3">
      <ErrorMessage v-if="store.error" class="selectable min-w-0 flex-1">{{ store.error }}</ErrorMessage>
      <div class="ml-auto flex gap-2">
        <Button variant="ghost" @click="close">{{ t("common.back") }}</Button>
        <Button type="submit" variant="primary">{{ t("common.save") }}</Button>
      </div>
    </div>
  </form>
</template>
