<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import AccountBar from "./lib/AccountBar.svelte";
  import BlfGrid from "./lib/BlfGrid.svelte";
  import CallPanel from "./lib/CallPanel.svelte";
  import DialPad from "./lib/DialPad.svelte";
  import IncomingDialog from "./lib/IncomingDialog.svelte";
  import AccountForm from "./lib/AccountForm.svelte";
  import { takeOpenOptions } from "./lib/api";
  import Recents from "./lib/Recents.svelte";
  import SettingsDialog from "./lib/SettingsDialog.svelte";
  import TransferDialog from "./lib/TransferDialog.svelte";
  import UpdateBanner from "./lib/UpdateBanner.svelte";
  import { store, who } from "./lib/state.svelte";

  onMount(() => {
    const unlisten = store.init();
    unlisten.catch(store.fail);
    store.checkUpdate();
    // Tray "Options": the flag covers a window created by the click, the event an already open one.
    const openOptions = () => takeOpenOptions().then((open) => open && store.openOptions(), store.fail);
    openOptions();
    const unlistenOptions = listen("open-options", openOptions);
    return () => {
      for (const u of [unlisten, unlistenOptions])
        u.then(
          (f) => f(),
          () => {},
        );
    };
  });
</script>

<main>
  <div class="top">
    <div class="grow"><AccountBar /></div>
    <button type="button" class="btn ghost gear" onclick={() => store.openOptions()} aria-label="Options" title="Options">
      <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
        <circle cx="12" cy="12" r="3" /><path d="M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M4.9 19.1 7 17M17 7l2.1-2.1" />
      </svg>
    </button>
  </div>
  {#if store.update}<UpdateBanner update={store.update} />{/if}
  {#if store.error}<p class="error selectable" role="alert">{store.error}</p>{/if}

  {#if store.call}
    {#if store.held}<p class="held selectable">{who(store.held)} - en attente</p>{/if}
    {#key store.call.call}<CallPanel call={store.call} />{/key}
    <!-- The panel transfers the first call, also while the call panel controls the consult call. -->
    {#if store.transfer}<TransferDialog call={store.app.calls[0]} />{/if}
  {:else if store.app.accounts.length}
    <DialPad />
  {/if}
  {#if store.app.waiting}<p class="waiting">Appel en attente : {who(store.app.waiting)}</p>{/if}

  {#if store.app.blf.length}<BlfGrid />{/if}
  <Recents />
</main>

<!-- Not before the first config: saving defaults would overwrite the real settings. -->
{#if store.options && store.loaded}<SettingsDialog />{/if}
<!-- After the settings dialog: opened from it, the form stacks on top. -->
{#if store.form}<AccountForm />{/if}
<!-- Last, so it stacks above the dialogs that cover the call panel. -->
{#if (store.options || store.form) && store.ringing}<IncomingDialog call={store.ringing} />{/if}

<style>
  main {
    height: 100%;
    overflow-y: auto;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .top {
    display: flex;
    align-items: flex-start;
    gap: 6px;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .gear {
    padding: 0 9px;
  }
  .error {
    margin: 0;
    color: var(--danger);
    font-size: 12px;
  }
  .waiting {
    margin: 0;
    color: var(--warn);
    font-size: 12px;
  }
  .held {
    margin: 0;
    color: var(--muted);
    font-size: 12px;
  }
</style>
