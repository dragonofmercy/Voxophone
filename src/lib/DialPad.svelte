<script lang="ts">
  import { Grid3x3 } from "@lucide/svelte";
  import { dial } from "./api";
  import Keypad from "./Keypad.svelte";
  import { store } from "./state.svelte";

  let number = $state("");
  let pad = $state(false);

  function submit(e: SubmitEvent) {
    e.preventDefault();
    const n = number.trim();
    if (!n) return;
    store.error = null;
    dial(null, n).then(() => (number = ""), store.fail);
  }
</script>

<form onsubmit={submit}>
  <div class="row">
    <input class="field" bind:value={number} placeholder="Numéro" aria-label="Numéro à appeler" autocomplete="off" />
    <button type="button" class="btn ghost" onclick={() => (pad = !pad)} aria-label="Clavier" aria-pressed={pad} title="Clavier"><Grid3x3 size={16} aria-hidden="true" /></button>
    <button type="submit" class="btn ok" disabled={!number.trim()}>Appeler</button>
  </div>
  {#if pad}<Keypad onkey={(k) => (number += k)} />{/if}
</form>

<style>
  .row {
    display: flex;
    gap: 6px;
  }
  input {
    flex: 1;
    min-width: 0;
  }
  .row .btn {
    padding: 0 12px;
  }
</style>
