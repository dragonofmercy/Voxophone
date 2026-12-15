<script setup lang="ts">
import { Settings } from "@lucide/vue";
import { listen } from "@tauri-apps/api/event";
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import AccountBar from "../components/AccountBar.vue";
import Contacts from "../components/Contacts.vue";
import HotkeyGrid from "../components/hotkeys/HotkeyGrid.vue";
import Recents from "../components/Recents.vue";
import CallPanel from "../components/CallPanel.vue";
import DialPad from "../components/DialPad.vue";
import TransferDialog from "../components/TransferDialog.vue";
import Button from "../components/ui/Button.vue";
import ErrorMessage from "../components/ui/ErrorMessage.vue";
import Tabs from "../components/ui/Tabs.vue";
import UpdateBanner from "../components/UpdateBanner.vue";
import { openWindow } from "../lib/api";
import { activeDirectories } from "../lib/contacts";
import { t } from "../lib/i18n";
import { store, who } from "../lib/state";

// True while the settings window is open: it blocks this one (tray.rs).
const blocked = ref(false);
const unlistenBlocked = listen<boolean>("blocked", (e) => (blocked.value = e.payload));

const hasDirectory = computed(() => activeDirectories(store.account?.key ?? "").length > 0);
const tabs = computed(() => [{ value: "recents" as const, label: t("recents.title") }, { value: "contacts" as const, label: t("contacts.title") }, ...(hasDirectory.value ? [{ value: "directory" as const, label: t("contacts.directoryTitle") }] : [])]);
// The shown tab can go away: directory unticked or deleted, other account picked.
watch(hasDirectory, (has) => {
    if (!has && store.tab === "directory") store.tab = "contacts";
});

let unlisten: Promise<() => void>;
onMounted(() => {
    unlisten = store.init();
    unlisten.catch(store.fail);
    store.checkUpdate();
});
onUnmounted(() => {
    for (const u of [unlisten, unlistenBlocked])
        u.then(
            (f) => f(),
            () => {},
        );
});
</script>

<template>
    <main class="flex h-full flex-col gap-3 overflow-hidden p-3">
        <div class="flex items-start gap-1.5">
            <div class="min-w-0 flex-1"><AccountBar /></div>
            <Button size="icon" :aria-label="t('common.settings')" :title="t('common.settings')" @click="store.run(openWindow('general'))"><Settings :size="16" aria-hidden="true" /></Button>
        </div>
        <UpdateBanner v-if="store.update" :update="store.update" />
        <ErrorMessage v-if="store.error" class="selectable">{{ store.error }}</ErrorMessage>
        <CallPanel v-if="store.call" :key="store.call.call" :call="store.call" />
        <CallPanel v-else-if="store.ended" :key="`ended-${store.ended.atMs}`" :call="store.ended.call" :ended="store.ended.reason" />
        <DialPad v-else-if="store.app.accounts.length" />
        <p v-if="store.held" class="selectable m-0 text-sm text-muted">{{ t("main.held", { name: who(store.held) }) }}</p>
        <p v-if="store.app.waiting" class="m-0 text-sm text-warn">{{ t("main.waiting", { name: who(store.app.waiting) }) }}</p>
        <!-- The panel transfers the first call, also while the call panel controls the consult call. -->
        <TransferDialog v-if="store.call && store.transfer" :call="store.app.calls[0]" />
        <HotkeyGrid />
        <div class="flex min-h-32 flex-1 flex-col">
            <Tabs v-model="store.tab" :tabs="tabs" :label="t('main.tabs')" class="mb-1.5" />
            <!-- All stay mounted: a contact or a search being typed survives a look at the Journal. -->
            <Recents v-show="store.tab === 'recents'" role="tabpanel" :aria-label="t('recents.title')" />
            <Contacts v-show="store.tab === 'contacts'" tab="contacts" role="tabpanel" :aria-label="t('contacts.title')" />
            <Contacts v-if="hasDirectory" v-show="store.tab === 'directory'" tab="directory" role="tabpanel" :aria-label="t('contacts.directoryTitle')" />
        </div>
        <div v-if="blocked" class="fixed inset-0 z-50 bg-black/50" aria-hidden="true"></div>
    </main>
</template>
