<script setup lang="ts">
import { Settings } from "@lucide/vue";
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
import { t } from "../lib/i18n";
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
            <Button size="icon" :aria-label="t('common.settings')" :title="t('common.settings')" @click="store.run(openWindow('general'))"><Settings :size="16" aria-hidden="true" /></Button>
        </div>
        <UpdateBanner v-if="store.update" :update="store.update" />
        <ErrorMessage v-if="store.error" class="selectable">{{ store.error }}</ErrorMessage>

        <CallPanel v-if="store.call" :key="store.call.call" :call="store.call" />
        <DialPad v-else-if="store.app.accounts.length" />
        <p v-if="store.held" class="selectable m-0 text-sm text-muted">{{ t("main.held", { name: who(store.held) }) }}</p>
        <p v-if="store.app.waiting" class="m-0 text-sm text-warn">{{ t("main.waiting", { name: who(store.app.waiting) }) }}</p>
        <!-- The panel transfers the first call, also while the call panel controls the consult call. -->
        <TransferDialog v-if="store.call && store.transfer" :call="store.app.calls[0]" />

        <BlfGrid v-if="store.app.blf.length" />
        <Recents />
    </main>
</template>
