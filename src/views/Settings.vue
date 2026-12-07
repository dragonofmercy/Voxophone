<script setup lang="ts">
import { AudioLines, BellRing, Headphones, Info, Mic, Music, Network, Play, Plus, Square, Power, Scale, SlidersHorizontal, Speaker, UserRound, Volume, Volume1, Volume2, Wrench } from "@lucide/vue";
import { getVersion } from "@tauri-apps/api/app";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { onMounted, onUnmounted, ref, watchEffect } from "vue";
import AccountForm from "../components/AccountForm.vue";
import Button from "../components/ui/Button.vue";
import ConfirmDialog from "../components/ui/ConfirmDialog.vue";
import ErrorMessage from "../components/ui/ErrorMessage.vue";
import Input from "../components/ui/Input.vue";
import NavItem from "../components/ui/NavItem.vue";
import Select from "../components/ui/Select.vue";
import SettingsGroup from "../components/ui/SettingsGroup.vue";
import SettingsRow from "../components/ui/SettingsRow.vue";
import Slider from "../components/ui/Slider.vue";
import Switch from "../components/ui/Switch.vue";
import { deleteAccount, listAudioDevices, listRingDevices, saveSettings, setDefaultAccount, stopRingTest, testRing } from "../lib/api";
import logo from "../assets/logo.svg";
import { store } from "../lib/state";
import type { Account, AudioDevice, Settings } from "../lib/types";

const SECTIONS = [
  { id: "general", label: "Général", icon: SlidersHorizontal },
  { id: "audio", label: "Audio", icon: Volume2 },
  { id: "accounts", label: "Comptes", icon: UserRound },
  { id: "advanced", label: "Avancé", icon: Wrench },
];
const ABOUT = { id: "about", label: "À propos", icon: Info };
// shortcut: the 5 s matches ring.rs TEST_LENGTH instead of an end event from Rust; add one if the length becomes variable.
const testing = ref(false);
let testTimer: number | undefined;
function toggleTest() {
  clearTimeout(testTimer);
  testing.value = !testing.value;
  if (!testing.value) return void store.run(stopRingTest());
  store.run(testRing());
  testTimer = window.setTimeout(() => (testing.value = false), 5000);
}
onUnmounted(() => {
  clearTimeout(testTimer);
  if (testing.value) stopRingTest().catch(() => {});
});

const title = () => [...SECTIONS, ABOUT].find((s) => s.id === store.section)?.label;

// Every change is saved at once, with the whole object. Empty device = Windows default.
// Filled from the first config only: saving defaults before it would overwrite the real settings.
const saved = ref<Settings | null>(null);
const settings = ref<Settings | null>(null);
const port = ref("0");
const devices = ref<AudioDevice[]>([]);
const devicesLoaded = ref(false);
/** Ring outputs: WASAPI names (ring.rs), not the PJSIP list. */
const ringDevices = ref<string[]>([]);
const ringDevicesLoaded = ref(false);
const version = ref("");
const removing = ref<Account | null>(null);

let unlisten: Promise<() => void>;
let unlistenSection: Promise<() => void>;
onMounted(() => {
  unlisten = store.init();
  unlisten.catch(store.fail);
  // tray.rs open_window on an already open window.
  unlistenSection = listen<string>("section", (e) => (store.section = e.payload));
  unlistenSection.catch(store.fail);
  listAudioDevices().then((d) => {
    devices.value = d;
    devicesLoaded.value = true;
  }, store.fail);
  listRingDevices().then((d) => {
    ringDevices.value = d;
    ringDevicesLoaded.value = true;
  }, store.fail);
  getVersion().then((v) => (version.value = v), store.fail);
});
onUnmounted(() =>
  [unlisten, unlistenSection].forEach((u) =>
    u.then(
      (f) => f(),
      () => {},
    ),
  ),
);

watchEffect(() => {
  if (!store.loaded || saved.value) return;
  saved.value = { ...store.config.settings };
  settings.value = { ...store.config.settings };
  port.value = String(store.config.settings.sipPort);
});

// The saved device stays selectable when it is unplugged, so opening the window never changes it.
function choices(names: string[], current: string | null, loaded: boolean) {
  const all = current && !names.includes(current) ? [...names, current] : names;
  return [{ value: "", label: "Par défaut (Windows)" }, ...all.map((n) => ({ value: n, label: loaded && !names.includes(n) ? `${n} (absent)` : n }))];
}

const options = (input: boolean, current: string | null) =>
  choices(
    devices.value.filter((d) => (input ? d.input : d.output)).map((d) => d.name),
    current,
    devicesLoaded.value,
  );

const fileName = (path: string) => path.split(/[\\/]/).pop() || path;

// Rust test-decodes the file on save and refuses it when it cannot be read.
function pickRingtone() {
  store.error = null;
  open({ multiple: false, directory: false, filters: [{ name: "Audio", extensions: ["wav", "mp3", "ogg", "flac"] }] }).then((path) => {
    if (typeof path === "string") save({ ringtone: path });
  }, store.fail);
}

function save(change: Partial<Settings>) {
  const next = { ...settings.value!, ...change };
  settings.value = next;
  store.error = null;
  // A failed autostart toggle still saves the rest: re-read the config either way.
  saveSettings(next).catch((e) => {
    store.fail(e);
    // The toggle shows what Windows actually got (a failed autostart change keeps the old value).
    store.reloadConfig().then((c) => {
      if (c && settings.value) Object.assign(settings.value, { autostart: c.settings.autostart, ringtone: c.settings.ringtone });
      store.fail(e);
    });
  });
}

function savePort() {
  const p = port.value.trim();
  if (!/^\d+$/.test(p) || Number(p) > 65535) {
    store.error = "Le port SIP doit être un nombre entre 0 et 65535.";
    return;
  }
  if (Number(p) !== settings.value!.sipPort) save({ sipPort: Number(p) });
  else store.error = null;
}

const label = (a: Account) => a.displayName.trim() || a.extension;
const busy = (key: string) => store.app.calls.some((c) => c.key === key) || store.app.waiting?.key === key;

function remove() {
  const key = removing.value!.key;
  removing.value = null;
  store.run(deleteAccount(key));
}
</script>

<template>
  <div class="flex h-full text-base">
    <nav class="flex w-50 shrink-0 flex-col gap-0.5 border-r border-line bg-bg0/50 p-2.5" aria-label="Paramètres">
      <NavItem v-for="s in SECTIONS" :key="s.id" :icon="s.icon" :label="s.label" :active="store.section === s.id" @click="store.section = s.id" />
      <hr class="mx-1 my-1.5 border-0 border-t border-line" />
      <NavItem :icon="ABOUT.icon" :label="ABOUT.label" :active="store.section === ABOUT.id" @click="store.section = ABOUT.id" />
    </nav>

    <main class="min-w-0 flex-1 overflow-y-auto p-7.5">
      <h1 class="m-0 mb-5 text-[22px] font-semibold">{{ title() }}</h1>
      <ErrorMessage v-if="store.error && !store.form" class="selectable mb-4">{{ store.error }}</ErrorMessage>

      <template v-if="settings && saved">
        <SettingsGroup v-if="store.section === 'general'" heading="Démarrage">
          <SettingsRow as="label" :icon="Power" title="Lancer au démarrage de Windows">
            <Switch :model-value="settings.autostart" aria-label="Lancer au démarrage de Windows" @update:model-value="(v: boolean) => save({ autostart: v })" />
          </SettingsRow>
        </SettingsGroup>

        <template v-else-if="store.section === 'audio'">
          <SettingsGroup>
            <SettingsRow :icon="Mic" title="Microphone">
              <Select class="w-64" :model-value="settings.capture ?? ''" :options="options(true, saved.capture)" label="Microphone" @update:model-value="(v: string) => save({ capture: v || null })" />
            </SettingsRow>
            <!-- Sliders save on release (change): accounts.json is written on each save. -->
            <SettingsRow :icon="AudioLines" title="Volume du microphone">
              <Slider v-model="settings.micVolume" :max="200" label="Volume du microphone" @change="save({})" />
            </SettingsRow>
            <SettingsRow :icon="Speaker" title="Haut-parleur">
              <Select class="w-64" :model-value="settings.playback ?? ''" :options="options(false, saved.playback)" label="Haut-parleur" @update:model-value="(v: string) => save({ playback: v || null })" />
            </SettingsRow>
            <SettingsRow :icon="Volume2" title="Volume du haut-parleur">
              <Slider v-model="settings.speakerVolume" :max="200" label="Volume du haut-parleur" @change="save({})" />
            </SettingsRow>
          </SettingsGroup>

          <SettingsGroup heading="Sonnerie">
            <SettingsRow :icon="Music" title="Son de sonnerie" :description="settings.ringtone ? fileName(settings.ringtone) : 'Par défaut'">
              <div class="flex shrink-0 gap-1">
                <Button variant="ghost" size="sm" @click="pickRingtone">Changer...</Button>
                <Button variant="ghost" size="sm" :disabled="!settings.ringtone" @click="save({ ringtone: null })">Par défaut</Button>
                <Button variant="ghost" size="sm" :title="testing ? 'Arrêter la sonnerie' : 'Jouer la sonnerie quelques secondes'" @click="toggleTest"
                  ><component :is="testing ? Square : Play" :size="14" aria-hidden="true" />{{ testing ? "Stop" : "Tester" }}</Button
                >
              </div>
            </SettingsRow>
            <SettingsRow :icon="BellRing" title="Sortie de la sonnerie">
              <Select class="w-64" :model-value="settings.ringDevice ?? ''" :options="choices(ringDevices, saved.ringDevice, ringDevicesLoaded)" label="Sortie de la sonnerie" @update:model-value="(v: string) => save({ ringDevice: v || null })" />
            </SettingsRow>
            <SettingsRow :icon="Volume1" title="Volume de la sonnerie">
              <Slider v-model="settings.ringVolume" label="Volume de la sonnerie" @change="save({})" />
            </SettingsRow>
            <SettingsRow as="label" :icon="Headphones" title="Sonner aussi dans le casque" description="Le périphérique d'appel sonne en plus de la sortie choisie">
              <Switch :model-value="settings.ringOnHeadset" aria-label="Sonner aussi dans le casque" @update:model-value="(v: boolean) => save({ ringOnHeadset: v })" />
            </SettingsRow>
            <SettingsRow :icon="Volume" title="Volume dans le casque" description="Volume de la sonnerie quand le casque n'est pas la sortie de la sonnerie" :class="{ 'opacity-50': !settings.ringOnHeadset }">
              <Slider v-model="settings.headsetRingVolume" :disabled="!settings.ringOnHeadset" label="Volume dans le casque" @change="save({})" />
            </SettingsRow>
          </SettingsGroup>
          <ErrorMessage v-if="store.app.ringError" class="selectable -mt-3 mb-5">{{ store.app.ringError }}</ErrorMessage>
        </template>

        <SettingsGroup v-else-if="store.section === 'advanced'" heading="Réseau">
          <SettingsRow as="label" :icon="Network" title="Port SIP local (0 = automatique)" description="Pris en compte au prochain démarrage.">
            <Input v-model="port" class="w-24" inputmode="numeric" autocomplete="off" aria-label="Port SIP local (0 = automatique)" @change="savePort" />
          </SettingsRow>
        </SettingsGroup>
      </template>

      <template v-if="store.section === 'accounts'">
        <SettingsGroup v-if="store.config.accounts.length">
          <SettingsRow v-for="a in store.config.accounts" :key="a.key" :icon="UserRound" :title="label(a)" :description="`Poste ${a.extension}`">
            <div class="flex shrink-0 gap-1">
              <Button variant="ghost" size="sm" @click="store.editAccount(a)">Modifier</Button>
              <Button variant="danger" size="sm" :disabled="busy(a.key)" :title="busy(a.key) ? 'Impossible pendant un appel sur ce compte' : undefined" @click="removing = a">Supprimer</Button>
              <!-- Never "no default": the current default cannot be unset, only another account picked. -->
              <Button :variant="a.isDefault ? 'primary' : 'default'" size="sm" :aria-pressed="a.isDefault" :disabled="a.isDefault" @click="store.run(setDefaultAccount(a.key))">Par défaut</Button>
            </div>
          </SettingsRow>
        </SettingsGroup>
        <p v-else-if="store.loaded" class="mt-0 mb-4 text-muted">Aucun compte configuré</p>
        <Button :disabled="!store.loaded" @click="store.editAccount()"><Plus :size="16" aria-hidden="true" />Ajouter un compte</Button>
      </template>

      <img v-if="store.section === 'about'" :src="logo" alt="Voxophone" class="mb-6 block h-10 w-auto" />
      <SettingsGroup v-if="store.section === 'about'">
        <SettingsRow :icon="Info" title="Voxophone" :description="version && `Version ${version}`" />
        <SettingsRow :icon="Scale" title="Licence" description="GPL-3.0" />
      </SettingsGroup>
    </main>
  </div>

  <AccountForm v-if="store.form" />
  <ConfirmDialog v-if="removing" title="Supprimer le compte" :message="`Supprimer le compte ${label(removing)} ? Son mot de passe enregistré sera aussi supprimé.`" confirm-label="Supprimer" @confirm="remove" @cancel="removing = null" />
</template>
