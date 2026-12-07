<script setup lang="ts">
import { getCurrentWindow } from "@tauri-apps/api/window";
import { onMounted, onUnmounted, ref, watchEffect } from "vue";
import Button from "../components/ui/Button.vue";
import ErrorMessage from "../components/ui/ErrorMessage.vue";
import FieldLabel from "../components/ui/FieldLabel.vue";
import Input from "../components/ui/Input.vue";
import SectionTitle from "../components/ui/SectionTitle.vue";
import Select from "../components/ui/Select.vue";
import Switch from "../components/ui/Switch.vue";
import { listAudioDevices, saveSettings } from "../lib/api";
import { store } from "../lib/state";
import type { AudioDevice, Settings } from "../lib/types";

// Edited locally, sent on Enregistrer. Empty device = Windows default.
// Filled from the first config only: saving defaults before it would overwrite the real settings.
const saved = ref<Settings | null>(null);
const capture = ref("");
const playback = ref("");
const autostart = ref(false);
const port = ref("0");
const devices = ref<AudioDevice[]>([]);
const devicesLoaded = ref(false);

let unlisten: Promise<() => void>;
onMounted(() => {
  unlisten = store.init();
  unlisten.catch(store.fail);
  listAudioDevices().then((d) => {
    devices.value = d;
    devicesLoaded.value = true;
  }, store.fail);
});
onUnmounted(() =>
  unlisten.then(
    (f) => f(),
    () => {},
  ),
);

watchEffect(() => {
  if (!store.loaded || saved.value) return;
  const s = { ...store.config.settings };
  saved.value = s;
  capture.value = s.capture ?? "";
  playback.value = s.playback ?? "";
  autostart.value = s.autostart;
  port.value = String(s.sipPort);
});

// The saved device stays selectable when it is unplugged, so opening the window never changes it.
function options(input: boolean, current: string | null) {
  const names = devices.value.filter((d) => (input ? d.input : d.output)).map((d) => d.name);
  if (current && !names.includes(current)) names.push(current);
  return [{ value: "", label: "Par défaut (Windows)" }, ...names.map((n) => ({ value: n, label: devicesLoaded.value && n === current && !devices.value.some((d) => d.name === n) ? `${n} (absent)` : n }))];
}

const close = () => getCurrentWindow().close().catch(store.fail);

function save() {
  const p = port.value.trim();
  if (!/^\d+$/.test(p) || Number(p) > 65535) {
    store.error = "Le port SIP doit être un nombre entre 0 et 65535.";
    return;
  }
  store.error = null;
  // A failed autostart toggle still saves the rest: re-read the config either way.
  saveSettings({ autostart: autostart.value, capture: capture.value || null, playback: playback.value || null, sipPort: Number(p) }).then(close, (e) => {
    store.fail(e);
    // The toggle shows what Windows actually got (a failed autostart change keeps the old value).
    store.reloadConfig().then((c) => {
      if (c) autostart.value = c.settings.autostart;
      store.fail(e);
    });
  });
}
</script>

<template>
  <main class="h-full overflow-y-auto p-3.5 text-base">
    <template v-if="saved">
      <SectionTitle>Audio</SectionTitle>
      <div class="flex flex-col gap-2">
        <div>
          <FieldLabel>Microphone</FieldLabel>
          <Select v-model="capture" :options="options(true, saved.capture)" label="Microphone" />
        </div>
        <div>
          <FieldLabel>Haut-parleur</FieldLabel>
          <Select v-model="playback" :options="options(false, saved.playback)" label="Haut-parleur" />
        </div>
      </div>

      <SectionTitle class="mt-3.5">Général</SectionTitle>
      <label class="flex cursor-pointer items-center justify-between gap-3">
        <span>Lancer au démarrage de Windows</span>
        <Switch v-model="autostart" />
      </label>
      <details class="mt-2.5">
        <summary class="mb-2 cursor-pointer text-muted">Avancé</summary>
        <label>
          <FieldLabel>Port SIP local (0 = automatique)</FieldLabel>
          <Input v-model="port" class="w-full" inputmode="numeric" autocomplete="off" />
        </label>
        <p class="mt-1 mb-0 text-sm text-muted">Pris en compte au prochain démarrage.</p>
      </details>
    </template>

    <ErrorMessage v-if="store.error" class="selectable mt-2.5">{{ store.error }}</ErrorMessage>
    <div class="mt-3.5 flex justify-end gap-2">
      <Button variant="ghost" @click="close">Fermer</Button>
      <Button variant="primary" :disabled="!saved" @click="save">Enregistrer</Button>
    </div>
  </main>
</template>
