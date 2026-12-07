<script setup lang="ts">
import { ref, toRaw } from "vue";
import { saveAccount } from "../lib/api";
import { store } from "../lib/state";
import BlfEditor from "./BlfEditor.vue";
import Button from "./ui/Button.vue";
import Dialog from "./ui/Dialog.vue";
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
  if (!/^\d+$/.test(a.extension.trim())) return "Le poste est obligatoire et ne doit contenir que des chiffres.";
  if (isNew && !password.value) return "Le mot de passe est obligatoire.";
  if (!a.server.trim()) return "Le serveur est obligatoire.";
  if (!a.pickupPrefix.trim()) return "Le préfixe d'interception est obligatoire.";
  return null;
}

function submit() {
  store.error = check();
  if (store.error) return;
  const account = { ...toRaw(a), blf: [...a.blf], displayName: a.displayName.trim(), extension: a.extension.trim(), authUser: auth.value.trim() || null, server: a.server.trim(), pickupPrefix: a.pickupPrefix.trim() };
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
  <Dialog @cancel="close">
    <form class="flex flex-col gap-2.5" novalidate @submit.prevent="submit">
      <SectionTitle>{{ isNew ? "Nouveau compte" : "Modifier le compte" }}</SectionTitle>
      <label>
        <FieldLabel>Nom affiché</FieldLabel>
        <Input v-model="a.displayName" class="w-full" autocomplete="off" />
      </label>
      <label>
        <FieldLabel>Poste</FieldLabel>
        <Input v-model="a.extension" class="w-full" inputmode="numeric" autocomplete="off" required />
      </label>
      <label>
        <FieldLabel>Mot de passe</FieldLabel>
        <Input v-model="password" class="w-full" type="password" :placeholder="isNew ? '' : 'Inchangé'" autocomplete="new-password" :required="isNew" />
      </label>
      <label>
        <FieldLabel>Serveur</FieldLabel>
        <Input v-model="a.server" class="w-full" autocomplete="off" required />
      </label>
      <details class="group flex flex-col gap-2.5">
        <summary class="cursor-pointer text-muted group-open:mb-2.5">Avancé</summary>
        <label>
          <FieldLabel>Identifiant d'authentification</FieldLabel>
          <Input v-model="auth" class="w-full" :placeholder="a.extension.trim() || 'Poste'" autocomplete="off" />
        </label>
        <label>
          <FieldLabel>Préfixe d'interception</FieldLabel>
          <Input v-model="a.pickupPrefix" class="w-full" autocomplete="off" required />
        </label>
      </details>
      <section class="mt-1">
        <SectionTitle>Postes supervisés</SectionTitle>
        <BlfEditor v-model:blf="a.blf" />
      </section>
      <ErrorMessage v-if="store.error" class="selectable mt-2.5">{{ store.error }}</ErrorMessage>
      <div class="mt-3.5 flex justify-end gap-2">
        <Button variant="ghost" @click="close">Annuler</Button>
        <Button type="submit" variant="primary">Enregistrer</Button>
      </div>
    </form>
  </Dialog>
</template>
