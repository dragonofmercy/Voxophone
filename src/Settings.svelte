<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import { listAudioDevices, saveSettings } from "./lib/api";
  import Select from "./lib/Select.svelte";
  import { store } from "./lib/state.svelte";
  import type { AudioDevice, Settings } from "./lib/types";

  // Edited locally, sent on Enregistrer. Empty device = Windows default.
  // Filled from the first config only: saving defaults before it would overwrite the real settings.
  let saved = $state<Settings | null>(null);
  let capture = $state("");
  let playback = $state("");
  let autostart = $state(false);
  let port = $state("0");
  let devices = $state<AudioDevice[]>([]);
  let devicesLoaded = $state(false);

  onMount(() => {
    const unlisten = store.init();
    unlisten.catch(store.fail);
    listAudioDevices().then((d) => {
      devices = d;
      devicesLoaded = true;
    }, store.fail);
    return () =>
      unlisten.then(
        (f) => f(),
        () => {},
      );
  });

  $effect(() => {
    if (!store.loaded || saved) return;
    const s = $state.snapshot(store.config.settings);
    saved = s;
    capture = s.capture ?? "";
    playback = s.playback ?? "";
    autostart = s.autostart;
    port = String(s.sipPort);
  });

  // The saved device stays selectable when it is unplugged, so opening the window never changes it.
  function options(input: boolean, current: string | null) {
    const names = devices.filter((d) => (input ? d.input : d.output)).map((d) => d.name);
    if (current && !names.includes(current)) names.push(current);
    return [{ value: "", label: "Par défaut (Windows)" }, ...names.map((n) => ({ value: n, label: devicesLoaded && n === current && !devices.some((d) => d.name === n) ? `${n} (absent)` : n }))];
  }

  const close = () => getCurrentWindow().close().catch(store.fail);

  function save() {
    const p = port.trim();
    if (!/^\d+$/.test(p) || Number(p) > 65535) {
      store.error = "Le port SIP doit être un nombre entre 0 et 65535.";
      return;
    }
    store.error = null;
    // A failed autostart toggle still saves the rest: re-read the config either way.
    saveSettings({ autostart, capture: capture || null, playback: playback || null, sipPort: Number(p) }).then(close, (e) => {
      store.fail(e);
      // The toggle shows what Windows actually got (a failed autostart change keeps the old value).
      store.reloadConfig().then((c) => {
        if (c) autostart = c.settings.autostart;
        store.fail(e);
      });
    });
  }
</script>

<main>
  {#if saved}
    <h2>Audio</h2>
    <div class="group">
      <div>
        <span class="lbl">Microphone</span>
        <Select bind:value={capture} options={options(true, saved.capture)} label="Microphone" />
      </div>
      <div>
        <span class="lbl">Haut-parleur</span>
        <Select bind:value={playback} options={options(false, saved.playback)} label="Haut-parleur" />
      </div>
    </div>

    <h2>Général</h2>
    <label class="option">
      <span>Lancer au démarrage de Windows</span>
      <span class="switch"><input type="checkbox" role="switch" bind:checked={autostart} /><span class="track"></span></span>
    </label>
    <details>
      <summary>Avancé</summary>
      <label>
        <span class="lbl">Port SIP local (0 = automatique)</span>
        <input class="field" bind:value={port} inputmode="numeric" autocomplete="off" />
      </label>
      <p class="muted">Pris en compte au prochain démarrage.</p>
    </details>
  {/if}

  {#if store.error}<p class="error selectable" role="alert">{store.error}</p>{/if}
  <div class="buttons">
    <button type="button" class="btn ghost" onclick={close}>Fermer</button>
    <button type="button" class="btn primary" onclick={save} disabled={!saved}>Enregistrer</button>
  </div>
</main>

<style>
  main {
    height: 100%;
    overflow-y: auto;
    padding: 14px;
    font-size: 13px;
  }
  h2:not(:first-child) {
    margin-top: 14px;
  }
  .group {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .option {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    cursor: pointer;
  }
  details {
    margin-top: 10px;
  }
  summary {
    color: var(--muted);
    cursor: pointer;
    margin-bottom: 8px;
  }
  input {
    width: 100%;
  }
  .muted {
    margin: 4px 0 0;
    color: var(--muted);
    font-size: 12px;
  }
</style>
