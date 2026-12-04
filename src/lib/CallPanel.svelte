<script lang="ts">
  import { answer, dtmf, hangup, hold, mute } from "./api";
  import Keypad from "./Keypad.svelte";
  import { store, who } from "./state.svelte";
  import type { CallView } from "./types";

  let { call }: { call: CallView } = $props();

  let now = $state(Date.now());
  let pad = $state(false);

  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });

  const ringingIn = $derived(call.incoming && ["calling", "ringing", "early"].includes(call.phase));
  const up = $derived(call.phase === "confirmed");
  // The receiving account only matters when there are several.
  const account = $derived(store.app.accounts.length > 1 ? store.app.accounts.find((a) => a.key === call.key)?.label : undefined);

  function duration(ms: number) {
    const s = Math.max(0, Math.floor(ms / 1000));
    const p = (n: number) => String(n).padStart(2, "0");
    const h = Math.floor(s / 3600);
    return (h ? `${h}:` : "") + `${p(Math.floor(s / 60) % 60)}:${p(s % 60)}`;
  }

  const status = $derived.by(() => {
    if (ringingIn) return "Appel entrant";
    if (call.phase === "calling") return "Appel...";
    if (call.phase === "ringing" || call.phase === "early") return "Sonnerie...";
    if (call.phase === "connecting") return "Connexion...";
    const t = call.sinceMs === null ? "" : duration(now - call.sinceMs);
    return call.held ? `${t} - En attente` : t;
  });
</script>

<section class="card" aria-label="Appel en cours">
  <div class="who selectable">{who(call)}</div>
  {#if call.name && call.remote && call.name !== call.remote}<div class="sub selectable">{call.remote}</div>{/if}
  <div class="sub">{status}{account ? ` - ${account}` : ""}</div>

  {#if ringingIn}
    <div class="row">
      <button type="button" class="btn ok" onclick={() => store.run(answer(call.call))}>Décrocher</button>
      <button type="button" class="btn danger" onclick={() => store.run(hangup(call.call))}>Refuser</button>
    </div>
  {:else}
    <div class="grid">
      <!-- Hold and mute reflect the backend state only, never toggled locally. -->
      <button type="button" class="btn ghost" class:on={call.held} aria-pressed={call.held} disabled={!up} onclick={() => store.run(hold(call.call, !call.held))}>Attente</button>
      <button type="button" class="btn ghost" class:on={call.muted} aria-pressed={call.muted} disabled={!up} onclick={() => store.run(mute(call.call, !call.muted))}>Muet</button>
      <button type="button" class="btn ghost" class:on={pad} aria-pressed={pad} disabled={!up} onclick={() => (pad = !pad)}>Clavier</button>
      <button type="button" class="btn ghost" class:on={!!store.transfer} aria-pressed={!!store.transfer} disabled={!up} onclick={() => (store.transfer ??= { call: call.call, target: "" })}>Transférer</button>
    </div>
    {#if pad && up}<Keypad onkey={(k) => store.run(dtmf(call.call, k))} />{/if}
    <button type="button" class="btn danger hang" onclick={() => store.run(hangup(call.call))}>Raccrocher</button>
  {/if}

  {#if call.error}<p class="error selectable" role="alert">{call.error}</p>{/if}
</section>

<style>
  .who {
    font-size: 16px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sub {
    color: var(--muted);
    font-size: 12px;
    margin-top: 2px;
    min-height: 15px;
  }
  .row,
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
    margin-top: 12px;
  }
  .btn {
    justify-content: center;
  }
  .btn.on {
    border-color: var(--accent);
    color: var(--text);
    background: rgba(var(--accent-rgb), 0.24);
  }
  .hang {
    width: 100%;
    margin-top: 8px;
  }
  .error {
    margin: 8px 0 0;
    color: var(--danger);
    font-size: 12px;
  }
</style>
