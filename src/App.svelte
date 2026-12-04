<script lang="ts">
  import { Settings, UserRound } from "@lucide/svelte";
  import { onMount } from "svelte";
  import AccountBar from "./lib/AccountBar.svelte";
  import BlfGrid from "./lib/BlfGrid.svelte";
  import CallPanel from "./lib/CallPanel.svelte";
  import DialPad from "./lib/DialPad.svelte";
  import { openWindow } from "./lib/api";
  import Recents from "./lib/Recents.svelte";
  import TransferDialog from "./lib/TransferDialog.svelte";
  import UpdateBanner from "./lib/UpdateBanner.svelte";
  import { store, who } from "./lib/state.svelte";

  onMount(() => {
    const unlisten = store.init();
    unlisten.catch(store.fail);
    store.checkUpdate();
    return () =>
      unlisten.then(
        (f) => f(),
        () => {},
      );
  });
</script>

<main>
  <div class="top">
    <div class="grow"><AccountBar /></div>
    <button type="button" class="btn ghost icon" onclick={() => store.run(openWindow("accounts"))} aria-label="Comptes" title="Comptes"><UserRound size={16} aria-hidden="true" /> </button>
    <button type="button" class="btn ghost icon" onclick={() => store.run(openWindow("settings"))} aria-label="Paramètres" title="Paramètres"><Settings size={16} aria-hidden="true" /> </button>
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
  .icon {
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
