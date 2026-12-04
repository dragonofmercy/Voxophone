<script lang="ts">
  import { onMount } from "svelte";
  import { answer, hangup } from "./api";
  import { store, who } from "./state.svelte";
  import type { CallView } from "./types";

  // Shown above Settings or AccountForm, which would otherwise hide the call panel. Their input stays as it is.
  let { call }: { call: CallView } = $props();

  let dialog: HTMLDialogElement;
  // The receiving account only matters when there are several (as in CallPanel).
  const account = $derived(store.app.accounts.length > 1 ? store.app.accounts.find((a) => a.key === call.key)?.label : undefined);

  onMount(() => dialog.showModal());
</script>

<!-- Escape does nothing here: it must not close the dialog underneath, nor drop the call. Chromium may still close it without a recent click: reopen while ringing. -->
<dialog bind:this={dialog} oncancel={(e) => e.preventDefault()} onclose={() => dialog.isConnected && dialog.showModal()} aria-label="Appel entrant">
  <h2>Appel entrant</h2>
  <p class="who selectable">{who(call)}</p>
  {#if call.name && call.remote && call.name !== call.remote}<p class="sub selectable">{call.remote}</p>{/if}
  {#if account}<p class="sub">Sur le compte {account}</p>{/if}
  {#if store.error}<p class="error selectable" role="alert">{store.error}</p>{/if}
  <div class="buttons">
    <button type="button" class="btn ok" onclick={() => store.run(answer(call.call))}>Décrocher</button>
    <button type="button" class="btn danger" onclick={() => store.run(hangup(call.call))}>Refuser</button>
  </div>
</dialog>

<style>
  p {
    margin: 0;
  }
  .who {
    font-size: 16px;
    font-weight: 600;
  }
  .sub {
    color: var(--muted);
  }
</style>
