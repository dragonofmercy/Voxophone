<script lang="ts">
  import { blindTransfer, completeAttended, dial, hangup, hold } from "./api";
  import { store, who } from "./state.svelte";
  import type { CallView } from "./types";

  // Non-modal on purpose: the BLF grid stays clickable to fill the target.
  let { call }: { call: CallView } = $props();

  /** Set once a supervised transfer started: the call put on hold. */
  let held = $state<number | null>(null);
  let seen = false;
  // The consult call is the other entry of `calls` (it is pushed after the held one).
  const consult = $derived(held === null ? null : (store.app.calls.find((c) => c.call !== held) ?? null));

  // Consult call gone (refused, hung up): back to choosing a target, the first call stays held.
  $effect(() => {
    if (consult) seen = true;
    else if (seen) {
      seen = false;
      held = null;
    }
  });

  const target = $derived(store.transfer?.target.trim() ?? "");

  function direct() {
    store.run(blindTransfer(call.call, target));
    store.transfer = null;
  }

  function supervised() {
    held = call.call;
    store.run(hold(call.call, true).then(() => dial(call.key, target)));
  }

  function complete() {
    if (held === null || !consult) return;
    store.run(completeAttended(held, consult.call));
    store.transfer = null;
  }

  // Back to the first call: drop the consult call and resume.
  function cancel() {
    if (held !== null) {
      if (consult) store.run(hangup(consult.call));
      store.run(hold(held, false));
    }
    store.transfer = null;
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && cancel()} />

{#if store.transfer}
  <div class="card" role="dialog" aria-label="Transfert">
    <h2>Transfert</h2>
    {#if held === null}
      <!-- svelte-ignore a11y_autofocus -->
      <input class="field" bind:value={store.transfer.target} placeholder="Numéro ou poste" aria-label="Numéro de destination" autocomplete="off" autofocus />
      <div class="row">
        <button type="button" class="btn primary" disabled={!target} onclick={direct}>Transfert direct</button>
        <button type="button" class="btn ghost" disabled={!target} onclick={supervised}>Transfert supervisé</button>
      </div>
      <button type="button" class="btn ghost close" onclick={cancel}>Fermer</button>
    {:else}
      <p class="sub">Consultation : {consult ? `${who(consult)} - ${consult.phase === "confirmed" ? "en ligne" : "appel..."}` : "appel..."}</p>
      <div class="row">
        {#if consult?.phase === "confirmed"}<button type="button" class="btn primary" onclick={complete}>Terminer le transfert</button>{/if}
        <button type="button" class="btn ghost" onclick={cancel}>Annuler</button>
      </div>
    {/if}
  </div>
{/if}

<style>
  input {
    width: 100%;
  }
  .row {
    display: flex;
    gap: 6px;
    margin-top: 8px;
  }
  .row .btn {
    flex: 1;
    justify-content: center;
    padding: 0 8px;
  }
  .close {
    width: 100%;
    justify-content: center;
    margin-top: 6px;
  }
  .sub {
    margin: 0;
    color: var(--muted);
  }
</style>
