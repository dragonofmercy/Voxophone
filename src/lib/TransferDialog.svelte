<script lang="ts">
  import { blindTransfer, completeAttended, dial, hangup, hold } from "./api";
  import { store, who } from "./state.svelte";
  import type { CallView } from "./types";

  // Non-modal on purpose: the BLF grid stays clickable to fill the target.
  // `call` is the call to transfer; during a supervised transfer it is on hold and the call panel controls the consult call.
  let { call }: { call: CallView } = $props();

  let seen = false;
  /** `failedDials` when the consult call was dialed: a higher count means it could not be placed. */
  let failedAt = 0;
  /** REFER sent: wait for the outcome. Success ends both calls (the panel closes), a refusal sets the error on `call`. */
  let completing = $state(false);
  const consult = $derived(store.consult);

  $effect(() => {
    const t = store.transfer;
    if (!t?.consulting) return;
    if (completing) {
      // Refused: back to the consult, both calls stay controllable and the error shows below.
      if (call.error) completing = false;
    } else if (consult) seen = true;
    else if (seen) {
      // Consult call gone (refused, hung up): back to choosing a target, the first call stays held.
      seen = false;
      t.consulting = false;
    } else if (store.app.failedDials !== failedAt) {
      // The consult call could not be placed: leave consult mode and resume the first call.
      t.consulting = false;
      store.run(hold(call.call, false));
    }
  });

  const target = $derived(store.transfer?.target.trim() ?? "");

  function direct() {
    store.run(blindTransfer(call.call, target));
    store.transfer = null;
  }

  function supervised() {
    const t = store.transfer;
    if (!t) return;
    const first = call.call;
    failedAt = store.app.failedDials;
    seen = false;
    t.consulting = true;
    store.error = null;
    // A rejected hold or dial: leave consult mode and resume the first call.
    hold(first, true)
      .then(() => dial(call.key, target))
      .catch((e) => {
        store.fail(e);
        t.consulting = false;
        hold(first, false).catch(store.fail);
      });
  }

  function complete() {
    if (!consult) return;
    // The backend clears it too, but a stale "Transfert refusé" must not end the wait before that state arrives.
    const first = store.app.calls.find((c) => c.call === call.call);
    if (first) first.error = null;
    completing = true;
    store.error = null;
    completeAttended(call.call, consult.call).catch((e) => {
      store.fail(e);
      completing = false;
    });
  }

  // Back to the first call: drop the consult call and resume.
  function cancel() {
    if (store.transfer?.consulting) {
      if (consult) store.run(hangup(consult.call));
      store.run(hold(call.call, false));
    }
    store.transfer = null;
  }
</script>

{#if store.transfer}
  <!-- Escape only when focus is inside the panel. -->
  <div class="card" role="dialog" aria-label="Transfert" tabindex="-1" onkeydown={(e) => e.key === "Escape" && !completing && cancel()}>
    <h2>Transfert</h2>
    {#if !store.transfer.consulting}
      <!-- svelte-ignore a11y_autofocus -->
      <input class="field" bind:value={store.transfer.target} placeholder="Numéro ou poste" aria-label="Numéro de destination" autocomplete="off" autofocus />
      <div class="row">
        <button type="button" class="btn primary" disabled={!target} onclick={direct}>Transfert direct</button>
        <button type="button" class="btn ghost" disabled={!target} onclick={supervised}>Transfert supervisé</button>
      </div>
      <button type="button" class="btn ghost close" onclick={cancel}>Fermer</button>
    {:else if completing}
      <p class="sub">Transfert en cours...</p>
    {:else}
      <p class="sub">Consultation : {consult ? `${who(consult)} - ${consult.phase === "confirmed" ? "en ligne" : "appel..."}` : "appel..."}</p>
      <div class="row">
        {#if consult?.phase === "confirmed"}<button type="button" class="btn primary" onclick={complete}>Terminer le transfert</button>{/if}
        <button type="button" class="btn ghost" onclick={cancel}>Annuler</button>
      </div>
    {/if}
    <!-- While consulting, the call panel shows the consult call: errors of the held call (e.g. a refused transfer) show here. -->
    {#if store.transfer.consulting && call.error}<p class="error selectable" role="alert">{call.error}</p>{/if}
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
  .error {
    margin: 8px 0 0;
    color: var(--danger);
    font-size: 12px;
  }
</style>
