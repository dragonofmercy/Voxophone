<script lang="ts">
  import { setDefaultAccount } from "./api";
  import { store } from "./state.svelte";
  import type { RegView } from "./types";

  const REG_TEXT: Record<RegView["kind"], string> = { off: "Non enregistré", registering: "Enregistrement en cours", ok: "Enregistré", failed: "Échec d'enregistrement" };

  let open = $state(false);
  let root = $state<HTMLDivElement>();

  const accounts = $derived(store.app.accounts);
  const current = $derived(accounts.find((a) => a.isDefault) ?? accounts[0]);
  const RANK: Record<RegView["kind"], number> = { ok: 0, registering: 1, off: 2, failed: 3 };
  // The closed bar shows the worst registration of all accounts: a failing non-default account must not go unnoticed.
  const worst = $derived(accounts.reduce<RegView>((w, a) => (RANK[a.reg.kind] > RANK[w.kind] ? a.reg : w), { kind: "ok" }));

  // Picking the current default does nothing: there is always exactly one default.
  function pick(key: string) {
    open = false;
    if (key !== current?.key) store.run(setDefaultAccount(key));
  }
</script>

<svelte:window onclick={(e) => open && !root?.contains(e.target as Node) && (open = false)} onkeydown={(e) => e.key === "Escape" && (open = false)} />

{#snippet dot(reg: RegView)}
  <span class="dot {reg.kind}" role="img" aria-label={REG_TEXT[reg.kind]} title={REG_TEXT[reg.kind]}></span>
{/snippet}

{#if current}
  <div class="bar" bind:this={root}>
    {#if accounts.length > 1}
      <button type="button" class="field current" onclick={() => (open = !open)} aria-label="Compte par défaut" aria-haspopup="listbox" aria-expanded={open}>
        {@render dot(worst)}
        <span class="label">{current.label}</span>
        <span class="count">{accounts.length} comptes</span>
      </button>
      {#if open}
        <div class="list" role="listbox" aria-label="Compte par défaut">
          {#each accounts as a (a.key)}
            <button type="button" role="option" aria-selected={a.key === current.key} class:active={a.key === current.key} onclick={() => pick(a.key)}>{@render dot(a.reg)}<span class="label">{a.label}</span></button>
          {/each}
        </div>
      {/if}
    {:else}
      <div class="field current">{@render dot(worst)}<span class="label">{current.label}</span></div>
    {/if}
    {#each accounts as a (a.key)}
      {#if a.reg.kind === "failed"}<p class="reason selectable">{a.key === current.key ? a.reg.reason : `Compte ${a.label} : ${a.reg.reason}`}</p>{/if}
    {/each}
  </div>
{:else}
  <p class="empty">Aucun compte configuré</p>
{/if}

<style>
  .bar {
    position: relative;
  }
  .current {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 10px;
    text-align: left;
  }
  button.current {
    cursor: pointer;
  }
  .label {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .count {
    color: var(--muted);
    font-size: 12px;
  }
  .reason {
    margin: 4px 0 0;
    color: var(--danger);
    font-size: 12px;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
    color: var(--muted);
  }
  .list {
    position: absolute;
    z-index: 20;
    left: 0;
    right: 0;
    top: 38px;
    padding: 5px;
    background: #0d1f38;
    border: 1px solid var(--line2);
    border-radius: 10px;
    box-shadow: 0 14px 34px rgba(0, 0, 0, 0.55);
  }
  .list button {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 32px;
    padding: 0 10px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--text);
    font:
      500 13px Inter,
      sans-serif;
    cursor: pointer;
    text-align: left;
  }
  .list button:hover {
    background: rgba(var(--accent-rgb), 0.16);
  }
  .list button.active {
    background: rgba(var(--accent-rgb), 0.24);
    color: #fff;
  }
</style>
