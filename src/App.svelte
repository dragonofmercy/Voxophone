<script lang="ts">
  import { onMount } from "svelte";
  import AccountBar from "./lib/AccountBar.svelte";
  import BlfGrid from "./lib/BlfGrid.svelte";
  import CallPanel from "./lib/CallPanel.svelte";
  import DialPad from "./lib/DialPad.svelte";
  import Recents from "./lib/Recents.svelte";
  import TransferDialog from "./lib/TransferDialog.svelte";
  import { store, who } from "./lib/state.svelte";

  onMount(() => {
    const unlisten = store.init();
    unlisten.catch(store.fail);
    return () =>
      unlisten.then(
        (f) => f(),
        () => {},
      );
  });
</script>

<main>
  <AccountBar />
  {#if store.error}<p class="error selectable" role="alert">{store.error}</p>{/if}

  {#if store.call}
    <CallPanel call={store.call} />
    {#if store.transfer}<TransferDialog call={store.call} />{/if}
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
</style>
