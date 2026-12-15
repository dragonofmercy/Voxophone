<script setup lang="ts">
import {
    AppWindow,
    ArrowDownAZ,
    BookUser,
    IdCard,
    Languages,
    AudioLines,
    AudioWaveform,
    Library,
    PanelBottom,
    Info,
    Mic,
    Music,
    Network,
    Pencil,
    Play,
    Plus,
    RefreshCw,
    Square,
    Power,
    Scale,
    SlidersHorizontal,
    Speaker,
    UserRound,
    Users,
    Volume2,
    Wrench,
    Star,
    Trash,
    UserPen,
    PhoneCall,
} from "@lucide/vue";
import { getVersion } from "@tauri-apps/api/app";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { computed, nextTick, onMounted, onUnmounted, ref, watchEffect } from "vue";
import AccountForm from "../components/AccountForm.vue";
import DirectoryForm from "../components/DirectoryForm.vue";
import Button from "../components/ui/Button.vue";
import ConfirmDialog from "../components/ui/ConfirmDialog.vue";
import ErrorMessage from "../components/ui/ErrorMessage.vue";
import NumberInput from "../components/ui/NumberInput.vue";
import TauriLogo from "../components/logos/TauriLogo.vue";
import VueLogo from "../components/logos/VueLogo.vue";
import NavItem from "../components/ui/NavItem.vue";
import Select from "../components/ui/Select.vue";
import SettingsGroup from "../components/ui/SettingsGroup.vue";
import SettingsPane from "../components/ui/SettingsPane.vue";
import SettingsRow from "../components/ui/SettingsRow.vue";
import Slider from "../components/ui/Slider.vue";
import Switch from "../components/ui/Switch.vue";
import { deleteAccount, deleteDirectory, listAudioDevices, previewVolumes, saveSettings, setAccountEnabled, setDefaultAccount, stopRingTest, testRing, updateDirectory } from "../lib/api";
import logo from "../assets/logo.svg";
import { i18n, t } from "../lib/i18n";
import { store } from "../lib/state";
import type { Account, AudioDevice, Directory, NamePart, Settings } from "../lib/types";

const SECTIONS = [
    { id: "general", icon: SlidersHorizontal },
    { id: "audio", icon: Volume2 },
    { id: "accounts", icon: UserRound },
    { id: "contacts", icon: BookUser },
    { id: "directories", icon: Library },
    { id: "advanced", icon: Wrench },
] as const;
const ABOUT = { id: "about", icon: Info } as const;
const sectionLabel = (id: (typeof SECTIONS)[number]["id"] | typeof ABOUT.id) => t(`settings.sections.${id}`);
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

// Comptes and Annuaires always open on the list: a form left open is discarded (it saves explicitly).
function go(id: string) {
    if (id === "accounts" && store.form) {
        store.form = null;
        store.error = null;
    }
    if (id === "directories") store.directory = null;
    rowError.value = null;
    store.section = id;
}

const title = () => {
    const s = [...SECTIONS, ABOUT].find((s) => s.id === store.section);
    return s && sectionLabel(s.id);
};

// Every change is saved at once, with the whole object. Empty device = Windows default.
// Filled from the first config only: saving defaults before it would overwrite the real settings.
const saved = ref<Settings | null>(null);
const settings = ref<Settings | null>(null);
const devices = ref<AudioDevice[]>([]);
const devicesLoaded = ref(false);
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
});

// The saved device stays selectable when it is unplugged, so opening the window never changes it.
function choices(names: string[], current: string | null, loaded: boolean) {
    const all = current && !names.includes(current) ? [...names, current] : names;
    return [{ value: "", label: t("settings.audio.defaultDevice") }, ...all.map((n) => ({ value: n, label: loaded && !names.includes(n) ? t("settings.audio.absentDevice", { name: n }) : n }))];
}

const options = (input: boolean, current: string | null) =>
    choices(
        devices.value.filter((d) => (input ? d.input : d.output)).map((d) => d.name),
        current,
        devicesLoaded.value,
    );

const languages = computed(() => [
    { value: "system", label: t("settings.general.languageSystem") },
    { value: "en", label: t("settings.general.languageEn") },
    { value: "fr", label: t("settings.general.languageFr") },
]);

const nameOrders = computed(() => [
    { value: "first", label: t("settings.contacts.firstLast") },
    { value: "last", label: t("settings.contacts.lastFirst") },
]);
const sortOrders = computed(() => [
    { value: "last", label: t("contacts.lastName") },
    { value: "first", label: t("contacts.firstName") },
]);

const fileName = (path: string) => path.split(/[\\/]/).pop() || path;

// Rust test-decodes the file on save and refuses it when it cannot be read.
function pickRingtone() {
    rowError.value = null;
    open({ multiple: false, directory: false, filters: [{ name: t("settings.audio.audioFiles"), extensions: ["wav", "mp3", "ogg", "flac"] }] }).then((path) => {
        if (typeof path === "string") save({ ringtone: path });
    }, store.fail);
}

// After the tick: the input listener can run before v-model updated the value.
const preview = () =>
    nextTick(() => {
        const s = settings.value;
        if (s) previewVolumes(s.micVolume, s.speakerVolume, s.ringVolume).catch(store.fail);
    });

// A failed save shows under the row of the changed setting.
const rowError = ref<{ field: keyof Settings; message: string } | null>(null);
const errorOf = (field: keyof Settings) => (rowError.value?.field === field ? rowError.value.message : null);

function save(change: Partial<Settings>) {
    const next = { ...settings.value!, ...change };
    const field = Object.keys(change)[0] as keyof Settings;
    settings.value = next;
    store.error = null;
    rowError.value = null;
    // A failed autostart toggle still saves the rest: re-read the config either way.
    saveSettings(next).catch((e) => {
        rowError.value = { field, message: String(e) };
        // The toggle shows what Windows actually got (a failed autostart change keeps the old value).
        store.reloadConfig().then((c) => {
            if (c && settings.value) Object.assign(settings.value, { autostart: c.settings.autostart, ringtone: c.settings.ringtone });
        });
    });
}

const label = (a: Account) => a.displayName.trim() || a.extension;
const busy = (key: string) => store.app.calls.some((c) => c.key === key) || store.app.waiting?.key === key;

function remove() {
    const key = removing.value!.key;
    removing.value = null;
    store.run(deleteAccount(key));
}

const directoryView = (d: Directory) => store.app.directories.find((v) => v.id === d.id);

/** Server, then how its contacts are doing; an error goes to the row's error line, under the last update that worked. */
function directoryState(d: Directory) {
    const view = directoryView(d);
    if (view?.updating) return `${d.server} - ${t("settings.directories.updating")}`;
    if (!view?.updatedMs) return d.server;
    const at = new Date(view.updatedMs);
    const locale = i18n.global.locale.value;
    const named = { count: view.count, date: at.toLocaleDateString(locale), time: at.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" }) };
    const today = at.toDateString() === new Date().toDateString();
    return `${d.server} - ${t(today ? "settings.directories.updatedToday" : "settings.directories.updated", named, view.count)}`;
}

const removingDirectory = ref<Directory | null>(null);
function removeDirectory() {
    const id = removingDirectory.value!.id;
    removingDirectory.value = null;
    store.run(deleteDirectory(id));
}
</script>

<template>
    <div class="flex h-full text-base">
        <nav class="flex w-50 shrink-0 flex-col gap-0.5 border-r bg-card p-2.5" :aria-label="t('common.settings')">
            <NavItem v-for="s in SECTIONS" :key="s.id" :icon="s.icon" :label="sectionLabel(s.id)" :active="store.section === s.id" @click="go(s.id)" />
            <hr class="mx-1 my-1.5 border-0 border-t" />
            <NavItem :icon="ABOUT.icon" :label="sectionLabel(ABOUT.id)" :active="store.section === ABOUT.id" @click="store.section = ABOUT.id" />
        </nav>

        <AccountForm v-if="store.form && store.section === 'accounts'" />
        <DirectoryForm v-else-if="store.directory && store.section === 'directories'" />
        <SettingsPane v-else :title="title()">
            <ErrorMessage v-if="store.error" class="selectable mb-4">{{ store.error }}</ErrorMessage>

            <template v-if="settings && saved">
                <SettingsGroup v-if="store.section === 'general'">
                    <SettingsRow :icon="Languages" :title="t('settings.general.language')" :error="errorOf('language')">
                        <Select class="w-64" :model-value="settings.language" :options="languages" :label="t('settings.general.language')" @update:model-value="(v: string) => save({ language: v })" />
                    </SettingsRow>
                    <SettingsRow :icon="Power" :title="t('settings.general.autostart')" :error="errorOf('autostart')">
                        <Switch :model-value="settings.autostart" :aria-label="t('settings.general.autostart')" @update:model-value="(v: boolean) => save({ autostart: v })" />
                    </SettingsRow>
                    <SettingsRow :icon="PanelBottom" :title="t('settings.general.keepInTray')" :error="errorOf('keepInTray')" :description="t('settings.general.keepInTrayHint')">
                        <Switch :model-value="settings.keepInTray" :aria-label="t('settings.general.keepInTray')" @update:model-value="(v: boolean) => save({ keepInTray: v })" />
                    </SettingsRow>
                    <SettingsRow :icon="AppWindow" :title="t('settings.general.showOnCall')" :error="errorOf('showOnCall')" :description="t('settings.general.showOnCallHint')">
                        <Switch :model-value="settings.showOnCall" :aria-label="t('settings.general.showOnCall')" @update:model-value="(v: boolean) => save({ showOnCall: v })" />
                    </SettingsRow>
                </SettingsGroup>

                <template v-else-if="store.section === 'audio'">
                    <SettingsGroup>
                        <SettingsRow :icon="Mic" :title="t('settings.audio.microphone')" :error="errorOf('capture')">
                            <Select class="w-64" :model-value="settings.capture ?? ''" :options="options(true, saved.capture)" :label="t('settings.audio.microphone')" @update:model-value="(v: string) => save({ capture: v || null })" />
                        </SettingsRow>
                        <!-- Sliders are heard while dragged (preview, not saved) and save on release: accounts.json is written on each save. -->
                        <SettingsRow :icon="AudioLines" :title="t('settings.audio.micVolume')" :error="errorOf('micVolume')">
                            <Slider v-model="settings.micVolume" :max="200" :label="t('settings.audio.micVolume')" @input="preview" @change="save({ micVolume: settings.micVolume })" />
                        </SettingsRow>
                        <SettingsRow :icon="AudioWaveform" :title="t('settings.audio.noiseSuppression')" :error="errorOf('noiseSuppression')" :description="t('settings.audio.noiseSuppressionHint')">
                            <Switch :model-value="settings.noiseSuppression" :aria-label="t('settings.audio.noiseSuppression')" @update:model-value="(v: boolean) => save({ noiseSuppression: v })" />
                        </SettingsRow>
                        <SettingsRow :icon="Speaker" :title="t('settings.audio.speaker')" :error="errorOf('playback')">
                            <Select class="w-64" :model-value="settings.playback ?? ''" :options="options(false, saved.playback)" :label="t('settings.audio.speaker')" @update:model-value="(v: string) => save({ playback: v || null })" />
                        </SettingsRow>
                        <SettingsRow :icon="Volume2" :title="t('settings.audio.speakerVolume')" :error="errorOf('speakerVolume')">
                            <Slider v-model="settings.speakerVolume" :max="200" :label="t('settings.audio.speakerVolume')" @input="preview" @change="save({ speakerVolume: settings.speakerVolume })" />
                        </SettingsRow>
                    </SettingsGroup>

                    <SettingsGroup :heading="t('settings.audio.ring')">
                        <SettingsRow :icon="Music" :title="t('settings.audio.ringtone')" :error="errorOf('ringtone') || store.app.ringError" :description="settings.ringtone ? fileName(settings.ringtone) : t('common.default')">
                            <div class="flex shrink-0 gap-1">
                                <Button size="sm" @click="pickRingtone">{{ t("settings.audio.change") }}</Button>
                                <Button size="sm" :disabled="!settings.ringtone" @click="save({ ringtone: null })">{{ t("common.default") }}</Button>
                                <Button size="sm" :title="testing ? t('settings.audio.stopTest') : t('settings.audio.test')" @click="toggleTest"
                                    ><component :is="testing ? Square : Play" :size="14" aria-hidden="true" />{{ testing ? t("settings.audio.stop") : t("settings.audio.try") }}</Button
                                >
                            </div>
                        </SettingsRow>
                        <SettingsRow :icon="Volume2" :title="t('settings.audio.ringVolume')" :error="errorOf('ringVolume')">
                            <Slider v-model="settings.ringVolume" :label="t('settings.audio.ringVolume')" @input="preview" @change="save({ ringVolume: settings.ringVolume })" />
                        </SettingsRow>
                    </SettingsGroup>
                </template>

                <SettingsGroup v-else-if="store.section === 'contacts'">
                    <SettingsRow :icon="IdCard" :title="t('settings.contacts.namesStartWith')" :error="errorOf('namesStartWith')">
                        <Select class="w-64" :model-value="settings.namesStartWith" :options="nameOrders" :label="t('settings.contacts.namesStartWith')" @update:model-value="(v: string) => save({ namesStartWith: v as NamePart })" />
                    </SettingsRow>
                    <SettingsRow :icon="ArrowDownAZ" :title="t('settings.contacts.sortNamesBy')" :error="errorOf('sortNamesBy')">
                        <Select class="w-64" :model-value="settings.sortNamesBy" :options="sortOrders" :label="t('settings.contacts.sortNamesBy')" @update:model-value="(v: string) => save({ sortNamesBy: v as NamePart })" />
                    </SettingsRow>
                    <SettingsRow :icon="Users" :title="t('settings.contacts.phonebookPerAccount')" :error="errorOf('phonebookPerAccount')" :description="t('settings.contacts.phonebookPerAccountHint')">
                        <Switch :model-value="settings.phonebookPerAccount" :aria-label="t('settings.contacts.phonebookPerAccount')" @update:model-value="(v: boolean) => save({ phonebookPerAccount: v })" />
                    </SettingsRow>
                </SettingsGroup>

                <SettingsGroup v-else-if="store.section === 'advanced'" :heading="t('settings.advanced.network')">
                    <SettingsRow :icon="Network" :title="t('settings.advanced.sipPort')" :error="errorOf('sipPort')" :description="t('settings.advanced.sipPortHint')">
                        <NumberInput
                            v-model="settings.sipPort"
                            class="w-32"
                            :max="65535"
                            autocomplete="off"
                            :aria-label="t('settings.advanced.sipPort')"
                            :decrease-label="t('common.decrease')"
                            :increase-label="t('common.increase')"
                            @change="(v: number) => save({ sipPort: v })"
                        />
                    </SettingsRow>
                </SettingsGroup>
            </template>

            <template v-if="store.section === 'accounts'">
                <SettingsGroup v-if="store.config.accounts.length">
                    <SettingsRow v-for="a in store.config.accounts" :key="a.key" :icon="UserRound" :title="label(a)" :description="t(a.enabled ? 'settings.accounts.extension' : 'settings.accounts.extensionDisabled', { extension: a.extension })">
                        <div class="flex shrink-0 gap-1">
                            <!-- Never "no default": the current default cannot be unset, only another account picked. -->
                            <Button size="icon" :aria-pressed="a.isDefault" :disabled="a.isDefault || !a.enabled" :class="{ 'text-warn': a.isDefault }" @click="store.run(setDefaultAccount(a.key))" :title="t('common.default')">
                                <Star size="16" aria-hidden="true" />
                            </Button>
                            <Button
                                size="icon"
                                :aria-pressed="a.enabled"
                                :disabled="busy(a.key)"
                                :class="{ 'text-ok': a.enabled }"
                                :title="busy(a.key) ? t('settings.accounts.busy') : a.enabled ? t('settings.accounts.disable') : t('settings.accounts.enable')"
                                @click="store.run(setAccountEnabled(a.key, !a.enabled))"
                            >
                                <Power size="16" aria-hidden="true" />
                            </Button>
                            <Button size="icon" @click="store.editAccount(a)" :title="t('common.edit')">
                                <UserPen size="16" aria-hidden="true" />
                            </Button>
                            <Button variant="danger" size="icon" :disabled="busy(a.key)" :title="busy(a.key) ? t('settings.accounts.busy') : t('common.remove')" @click="removing = a">
                                <Trash size="16" aria-hidden="true" />
                            </Button>
                        </div>
                    </SettingsRow>
                </SettingsGroup>
                <p v-else-if="store.loaded" class="mt-0 mb-4 text-muted">{{ t("common.noAccount") }}</p>
                <Button :disabled="!store.loaded" @click="store.editAccount()"><Plus :size="16" aria-hidden="true" />{{ t("settings.accounts.add") }}</Button>
            </template>

            <template v-if="store.section === 'directories'">
                <SettingsGroup v-if="store.config.directories.length">
                    <SettingsRow v-for="d in store.config.directories" :key="d.id" :icon="Library" :title="d.name" :description="directoryState(d)" :error="directoryView(d)?.updating ? null : directoryView(d)?.error">
                        <div class="flex shrink-0 gap-1">
                            <!-- Not disabled during an update, which would drop the keyboard focus: Rust ignores the click. -->
                            <Button size="icon" :title="t('settings.directories.update')" @click="store.run(updateDirectory(d.id))">
                                <RefreshCw size="16" aria-hidden="true" />
                            </Button>
                            <Button size="icon" :title="t('common.edit')" @click="store.editDirectory(d)">
                                <Pencil size="16" aria-hidden="true" />
                            </Button>
                            <Button variant="danger" size="icon" :title="t('common.remove')" @click="removingDirectory = d">
                                <Trash size="16" aria-hidden="true" />
                            </Button>
                        </div>
                    </SettingsRow>
                </SettingsGroup>
                <p v-else-if="store.loaded" class="mt-0 mb-4 text-muted">{{ t("settings.directories.none") }}</p>
                <Button :disabled="!store.loaded" @click="store.editDirectory()"><Plus :size="16" aria-hidden="true" />{{ t("settings.directories.add") }}</Button>
            </template>

            <template v-if="store.section === 'about'">
                <img :src="logo" alt="Voxophone" class="mb-2 block h-10 w-auto" />
                <SettingsGroup>
                    <SettingsRow :icon="Info" title="Voxophone" :description="version && t('settings.about.version', { version })" />
                    <SettingsRow :icon="Scale" :title="t('settings.about.license')" description="GPL-3.0" />
                </SettingsGroup>
                <SettingsGroup :heading="t('settings.about.thirdParty')">
                    <SettingsRow :icon="PhoneCall" title="PJSIP" description="2.18 - GPL-2.0-or-later - Teluu" />
                    <SettingsRow :icon="AudioWaveform" title="RNNoise" description="v0.2 - BSD-3-Clause - Xiph.Org" />
                    <SettingsRow :icon="TauriLogo" title="Tauri" description="2.13 - Apache-2.0 / MIT - Tauri Programme" />
                    <SettingsRow :icon="VueLogo" title="Vue" description="3.5 - MIT - Evan You" />
                </SettingsGroup>
            </template>
        </SettingsPane>
    </div>

    <ConfirmDialog
        v-if="removing"
        :message="t('settings.accounts.removeMessage', { name: label(removing) })"
        :detail="t(settings?.phonebookPerAccount ? 'settings.accounts.removeDetail' : 'settings.accounts.removeDetailShared')"
        :confirm-label="t('common.remove')"
        @confirm="remove"
        @cancel="removing = null"
    />
    <ConfirmDialog
        v-if="removingDirectory"
        :message="t('settings.directories.removeMessage', { name: removingDirectory.name })"
        :detail="t('settings.directories.removeDetail')"
        :confirm-label="t('common.remove')"
        @confirm="removeDirectory"
        @cancel="removingDirectory = null"
    />
</template>
