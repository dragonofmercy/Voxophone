<script setup lang="ts">
import { Settings, UserRound } from "@lucide/vue";
import { onMounted, onUnmounted } from "vue";
import AccountBar from "../components/AccountBar.vue";
import BlfGrid from "../components/BlfGrid.vue";
import CallPanel from "../components/CallPanel.vue";
import DialPad from "../components/DialPad.vue";
import Recents from "../components/Recents.vue";
import TransferDialog from "../components/TransferDialog.vue";
import Button from "../components/ui/Button.vue";
import ErrorMessage from "../components/ui/ErrorMessage.vue";
import UpdateBanner from "../components/UpdateBanner.vue";
import { openWindow } from "../lib/api";
import { store, who } from "../lib/state";

let unlisten: Promise<() => void>;
onMounted(() => {
  unlisten = store.init();
  unlisten.catch(store.fail);
  store.checkUpdate();
});
onUnmounted(() =>
  unlisten.then(
    (f) => f(),
    () => {},
  ),
);
</script>

<template>
  <main class="flex h-full flex-col gap-3 overflow-y-auto p-3">
    <div class="flex items-start gap-1.5">
      <div class="min-w-0 flex-1"><AccountBar /></div>
      <Button variant="ghost" size="icon" aria-label="Comptes" title="Comptes" @click="store.run(openWindow('accounts'))"><UserRound :size="16" aria-hidden="true" /></Button>
      <Button variant="ghost" size="icon" aria-label="Paramètres" title="Paramètres" @click="store.run(openWindow('settings'))"><Settings :size="16" aria-hidden="true" /></Button>
    </div>
    <UpdateBanner v-if="store.update" :update="store.update" />
    <ErrorMessage v-if="store.error" class="selectable">{{ store.error }}</ErrorMessage>

    <template v-if="store.call">
      <p v-if="store.held" class="selectable m-0 text-sm text-muted">{{ who(store.held) }} - en attente</p>
      <CallPanel :key="store.call.call" :call="store.call" />
      <!-- The panel transfers the first call, also while the call panel controls the consult call. -->
      <TransferDialog v-if="store.transfer" :call="store.app.calls[0]" />
    </template>
    <DialPad v-else-if="store.app.accounts.length" />
    <p v-if="store.app.waiting" class="m-0 text-sm text-warn">Appel en attente : {{ who(store.app.waiting) }}</p>

    <BlfGrid v-if="store.app.blf.length" />
    <Recents />
  </main>
</template>
