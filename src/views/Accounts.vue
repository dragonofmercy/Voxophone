<script setup lang="ts">
import { getCurrentWindow } from "@tauri-apps/api/window";
import { onMounted, onUnmounted, ref } from "vue";
import AccountForm from "../components/AccountForm.vue";
import Button from "../components/ui/Button.vue";
import ConfirmDialog from "../components/ui/ConfirmDialog.vue";
import ErrorMessage from "../components/ui/ErrorMessage.vue";
import { deleteAccount, setDefaultAccount } from "../lib/api";
import { store } from "../lib/state";
import type { Account } from "../lib/types";

const removing = ref<Account | null>(null);

let unlisten: Promise<() => void>;
onMounted(() => {
  unlisten = store.init();
  unlisten.catch(store.fail);
});
onUnmounted(() =>
  unlisten.then(
    (f) => f(),
    () => {},
  ),
);

const label = (a: Account) => a.displayName.trim() || a.extension;
const busy = (key: string) => store.app.calls.some((c) => c.key === key) || store.app.waiting?.key === key;

function remove() {
  const key = removing.value!.key;
  removing.value = null;
  store.run(deleteAccount(key));
}
</script>

<template>
  <main class="h-full overflow-y-auto p-3.5 text-base">
    <div class="flex flex-col gap-2">
      <div v-for="a in store.config.accounts" :key="a.key" class="flex flex-col gap-1 border-b border-line pb-2">
        <span class="truncate font-semibold">{{ label(a) }}</span>
        <div class="flex gap-1">
          <Button variant="ghost" size="sm" @click="store.editAccount(a)">Modifier</Button>
          <Button variant="danger" size="sm" :disabled="busy(a.key)" :title="busy(a.key) ? 'Impossible pendant un appel sur ce compte' : undefined" @click="removing = a">Supprimer</Button>
          <!-- Never "no default": the current default cannot be unset, only another account picked. -->
          <Button :variant="a.isDefault ? 'primary' : 'default'" size="sm" :aria-pressed="a.isDefault" :disabled="a.isDefault" @click="store.run(setDefaultAccount(a.key))">Par défaut</Button>
        </div>
      </div>
      <p v-if="!store.config.accounts.length && store.loaded" class="mt-1 mb-0 text-sm text-muted">Aucun compte configuré</p>
      <Button class="self-start" :disabled="!store.loaded" @click="store.editAccount()">Ajouter un compte</Button>
    </div>

    <ErrorMessage v-if="store.error && !store.form" class="selectable mt-2.5">{{ store.error }}</ErrorMessage>
    <div class="mt-3.5 flex justify-end gap-2">
      <Button variant="ghost" @click="getCurrentWindow().close().catch(store.fail)">Fermer</Button>
    </div>
  </main>

  <AccountForm v-if="store.form" />
  <ConfirmDialog v-if="removing" title="Supprimer le compte" :message="`Supprimer le compte ${label(removing)} ? Son mot de passe enregistré sera aussi supprimé.`" confirm-label="Supprimer" @confirm="remove" @cancel="removing = null" />
</template>
