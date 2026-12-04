<script lang="ts">
  import { Phone, PhoneCall, PhoneOff, PhoneOutgoing } from "@lucide/svelte";
  import { dial, pickup } from "./api";
  import { store } from "./state.svelte";
  import type { BlfState, BlfView } from "./types";

  // Icon and colour together: the state stays readable without colour.
  const ICON = { idle: Phone, ringing: PhoneCall, busy: PhoneOutgoing, unavailable: PhoneOff, unknown: PhoneOff };
  const STATE_TEXT: Record<BlfState, string> = { idle: "libre", busy: "occupé", ringing: "sonne", unavailable: "indisponible", unknown: "inconnu" };

  // In a call: any extension is a transfer target. Otherwise: pick up a ringing one, call a free one.
  const inCall = $derived(store.call?.phase === "confirmed");
  const enabled = (b: BlfView) => (store.call ? inCall : b.state === "ringing" || b.state === "idle");

  function act(b: BlfView) {
    if (store.call) store.transferTo(b.extension);
    else if (b.state === "ringing") store.run(pickup(b.key, b.extension));
    else store.run(dial(b.key, b.extension));
  }
</script>

<section>
  <h2>Postes</h2>
  <div class="grid">
    {#each store.app.blf as b, i (i)}
      {@const name = store.blfName(b.key, b.extension)}
      {@const Icon = ICON[b.state]}
      <button type="button" class="b {b.state}" disabled={!enabled(b)} onclick={() => act(b)} aria-label="{b.extension} {name}, {STATE_TEXT[b.state]}" title={STATE_TEXT[b.state]}>
        <span class="icon {b.state}"><Icon size={14} aria-hidden="true" /></span>
        <span class="ext">{b.extension}</span>
        {#if name}<span class="name">{name}</span>{/if}
      </button>
    {/each}
  </div>
</section>

<style>
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }
  .b {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    height: 32px;
    padding: 0 8px;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: rgba(15, 32, 58, 0.9);
    color: var(--text);
    font:
      500 13px Inter,
      sans-serif;
    text-align: left;
    cursor: pointer;
  }
  .b:hover:not(:disabled) {
    border-color: var(--accent);
  }
  .b:focus-visible {
    outline: none;
    border-color: var(--cyan);
  }
  .b:disabled {
    cursor: default;
  }
  .b.ringing {
    animation: blink 1s step-end infinite;
  }
  @keyframes blink {
    50% {
      border-color: var(--warn);
      box-shadow: 0 0 0 1px var(--warn);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .b.ringing {
      animation: none;
      border-color: var(--warn);
    }
  }
  .icon {
    display: inline-flex;
    flex: none;
    color: var(--muted);
  }
  .icon.idle {
    color: var(--text);
  }
  .icon.ringing {
    color: var(--warn);
  }
  .icon.busy {
    color: var(--danger);
  }
  .name {
    color: var(--muted);
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
