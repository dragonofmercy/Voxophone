<script setup lang="ts">
import type { Update } from "@tauri-apps/plugin-updater";
import { computed, ref } from "vue";
import { t } from "../lib/i18n";
import { store } from "../lib/state";
import Button from "./ui/Button.vue";

const { update } = defineProps<{ update: Update }>();
const progress = ref<number | null>(null);
// The installer closes Voxophone: never while a call is up or waiting.
const busy = computed(() => store.app.calls.length > 0 || store.app.waiting !== null);

/** Downloaded and verified package kept in memory, waiting for a free line. */
const ready = ref(false);

/** Downloads and checks the signature, then runs the installer (passive mode): it closes Voxophone and restarts it. */
async function install() {
    if (busy.value) return;
    try {
        if (!ready.value) {
            let total = 0;
            let done = 0;
            progress.value = 0;
            await update.download((e) => {
                if (e.event === "Started") total = e.data.contentLength ?? 0;
                if (e.event === "Progress") done += e.data.chunkLength;
                if (total) progress.value = Math.round((done / total) * 100);
            });
            progress.value = null;
            ready.value = true;
        }
        // A call may have arrived during the download: then the button waits for the line to be free.
        if (!busy.value) await update.install();
    } catch (e) {
        progress.value = null;
        store.error = t("update.failed", { error: String(e) });
    }
}
</script>

<template>
    <div class="flex flex-col gap-1 rounded-lg border border-cyan/45 bg-[linear-gradient(90deg,rgba(34,211,238,0.14),rgba(59,130,246,0.06))] px-2.5 py-2">
        <strong class="text-base text-text">{{ t("update.available", { version: update.version }) }}</strong>
        <small class="text-sm text-muted">{{ t("update.current", { version: update.currentVersion }) }}</small>
        <div class="mt-1 flex justify-end gap-1.5">
            <Button :disabled="progress !== null" @click="store.update = null">{{ t("update.later") }}</Button>
            <Button variant="primary" :disabled="progress !== null || busy" :title="busy ? t('update.busy') : undefined" @click="install">
                {{ progress !== null ? t("update.downloading", { progress }) : ready ? t("update.installNow") : t("update.install") }}
            </Button>
        </div>
    </div>
</template>
