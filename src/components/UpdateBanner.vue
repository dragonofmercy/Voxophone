<script setup lang="ts">
import type { Update } from "@tauri-apps/plugin-updater";
import { computed, ref } from "vue";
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
    store.error = `Mise à jour impossible : ${e}`;
  }
}
</script>

<template>
  <div class="flex flex-col gap-1 rounded-lg border border-cyan/45 bg-[linear-gradient(90deg,rgba(34,211,238,0.14),rgba(59,130,246,0.06))] px-2.5 py-2">
    <strong class="text-base text-text">Voxophone {{ update.version }} est disponible</strong>
    <small class="text-sm text-muted">Version actuelle : {{ update.currentVersion }}. Voxophone redémarre pour terminer la mise à jour.</small>
    <div class="mt-1 flex justify-end gap-1.5">
      <Button variant="ghost" :disabled="progress !== null" @click="store.update = null">Plus tard</Button>
      <Button variant="primary" :disabled="progress !== null || busy" :title="busy ? 'Impossible pendant un appel' : undefined" @click="install">
        {{ progress !== null ? `Téléchargement ${progress} %` : ready ? "Installer maintenant" : "Installer" }}
      </Button>
    </div>
  </div>
</template>
