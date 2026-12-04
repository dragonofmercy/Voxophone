<script lang="ts">
  import { onMount } from "svelte";
  import { deleteAccount, listAudioDevices, saveSettings, setDefaultAccount } from "./api";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import Select from "./Select.svelte";
  import { store } from "./state.svelte";
  import type { Account, AudioDevice } from "./types";

  // Edited locally, sent on Enregistrer. Empty device = Windows default.
  const saved = $state.snapshot(store.config.settings);
  let capture = $state(saved.capture ?? "");
  let playback = $state(saved.playback ?? "");
  let autostart = $state(saved.autostart);
  let port = $state(String(saved.sipPort));
  let devices = $state<AudioDevice[]>([]);
  let devicesLoaded = $state(false);
  let removing = $state<Account | null>(null);
  let dialog: HTMLDialogElement;

  onMount(() => {
    store.error = null;
    dialog.showModal();
    listAudioDevices().then((d) => {
      devices = d;
      devicesLoaded = true;
    }, store.fail);
  });

  // The saved device stays selectable when it is unplugged, so opening the dialog never changes it.
  function options(input: boolean, current: string | null) {
    const names = devices.filter((d) => (input ? d.input : d.output)).map((d) => d.name);
    if (current && !names.includes(current)) names.push(current);
    return [{ value: "", label: "Par défaut (Windows)" }, ...names.map((n) => ({ value: n, label: devicesLoaded && n === current && !devices.some((d) => d.name === n) ? `${n} (absent)` : n }))];
  }

  const label = (a: Account) => a.displayName.trim() || a.extension;
  const busy = (key: string) => store.app.calls.some((c) => c.key === key) || store.app.waiting?.key === key;

  function close() {
    store.error = null;
    store.options = false;
  }

  function save() {
    const p = port.trim();
    if (!/^\d+$/.test(p) || Number(p) > 65535) {
      store.error = "Le port SIP doit être un nombre entre 0 et 65535.";
      return;
    }
    store.error = null;
    // A failed autostart toggle still saves the rest: re-read the config either way.
    saveSettings({ autostart, capture: capture || null, playback: playback || null, sipPort: Number(p) }).then(
      () => {
        store.reloadConfig();
        close();
      },
      (e) => {
        store.fail(e);
        // The toggle shows what Windows actually got (a failed autostart change keeps the old value).
        store.reloadConfig().then((c) => {
          if (c) autostart = c.settings.autostart;
          store.fail(e);
        });
      },
    );
  }

  function remove() {
    const key = removing!.key;
    removing = null;
    store.run(deleteAccount(key));
  }
</script>

<dialog bind:this={dialog} oncancel={(e) => (e.preventDefault(), close())}>
  <h2>Comptes</h2>
  <div class="accounts">
    {#each store.config.accounts as a (a.key)}
      <div class="account">
        <span class="name">{label(a)}</span>
        <div class="actions">
          <button type="button" class="btn ghost" onclick={() => store.editAccount(a)}>Modifier</button>
          <button type="button" class="btn danger" onclick={() => (removing = a)} disabled={busy(a.key)} title={busy(a.key) ? "Impossible pendant un appel sur ce compte" : undefined}>Supprimer</button>
          <!-- Never "no default": the current default cannot be unset, only another account picked. -->
          <button type="button" class="btn" class:primary={a.isDefault} aria-pressed={a.isDefault} disabled={a.isDefault} onclick={() => store.run(setDefaultAccount(a.key))}>Par défaut</button>
        </div>
      </div>
    {:else}
      <p class="muted">Aucun compte configuré</p>
    {/each}
    <button type="button" class="btn add" onclick={() => store.editAccount()}>Ajouter un compte</button>
  </div>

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

  {#if store.error}<p class="error selectable" role="alert">{store.error}</p>{/if}
  <div class="buttons">
    <button type="button" class="btn ghost" onclick={close}>Fermer</button>
    <button type="button" class="btn primary" onclick={save}>Enregistrer</button>
  </div>
</dialog>

{#if removing}
  <ConfirmDialog title="Supprimer le compte" message="Supprimer le compte {label(removing)} ? Son mot de passe enregistré sera aussi supprimé." confirmLabel="Supprimer" onconfirm={remove} oncancel={() => (removing = null)} />
{/if}

<style>
  h2:not(:first-child) {
    margin-top: 14px;
  }
  .accounts,
  .group {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .account {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--line);
  }
  .name {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .actions {
    display: flex;
    gap: 4px;
  }
  .actions .btn {
    height: 28px;
    padding: 0 8px;
    font-size: 12px;
  }
  .add {
    align-self: flex-start;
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
