<script lang="ts">
  import { PhoneIncoming, PhoneMissed, PhoneOutgoing } from "@lucide/svelte";
  import { dial } from "./api";
  import { store, who } from "./state.svelte";
  import type { HistoryEntry } from "./types";

  // History is oldest first.
  const recent = $derived(store.history.slice(-10).reverse());

  function when(ms: number) {
    const d = new Date(ms);
    const today = d.toDateString() === new Date().toDateString();
    return today ? d.toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" }) : d.toLocaleDateString("fr-FR", { day: "2-digit", month: "2-digit" });
  }

  const kind = (e: HistoryEntry) => (!e.incoming ? "Appel sortant" : e.answered ? "Appel entrant" : "Appel manqué");

  // Call back from the account that handled it, when it still exists.
  function callBack(e: HistoryEntry) {
    store.run(dial(store.app.accounts.some((a) => a.key === e.key) ? e.key : null, e.remote));
  }
</script>

<section>
  <h2>Récents</h2>
  {#if recent.length}
    <ul>
      {#each recent as e, i (i)}
        <li>
          <button type="button" class:missed={e.incoming && !e.answered} disabled={!e.remote || !!store.call} onclick={() => callBack(e)} aria-label="{kind(e)} : {who(e)}, {when(e.atMs)}">
            <span class="dir" aria-hidden="true">
              {#if !e.incoming}<PhoneOutgoing size={14} />{:else if e.answered}<PhoneIncoming size={14} />{:else}<PhoneMissed size={14} />{/if}
            </span>
            <span class="who">{who(e)}</span>
            <span class="at">{when(e.atMs)}</span>
          </button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="empty">Aucun appel</p>
  {/if}
</section>

<style>
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  button {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 4px;
    border: 0;
    border-bottom: 1px solid var(--line);
    background: transparent;
    color: var(--text);
    font:
      500 13px Inter,
      sans-serif;
    text-align: left;
    cursor: pointer;
  }
  button:hover:not(:disabled) {
    background: rgba(var(--accent-rgb), 0.1);
  }
  button:focus-visible {
    outline: 1px solid var(--cyan);
  }
  button:disabled {
    cursor: default;
  }
  .missed {
    color: var(--danger);
  }
  .dir {
    display: inline-flex;
    width: 14px;
    color: var(--muted);
  }
  .missed .dir {
    color: var(--danger);
  }
  .who {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .at {
    color: var(--muted);
    font-size: 12px;
  }
  .empty {
    margin: 0;
    color: var(--dim);
  }
</style>
