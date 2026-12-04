<script lang="ts">
  import type { Update } from "@tauri-apps/plugin-updater";
  import { store } from "./state.svelte";

  let { update }: { update: Update } = $props();
  let progress = $state<number | null>(null);
  // The installer closes Voxophone: never while a call is up or waiting.
  let busy = $derived(store.app.calls.length > 0 || store.app.waiting !== null);

  /** Downloaded and verified package kept in memory, waiting for a free line. */
  let ready = $state(false);

  /** Downloads and checks the signature, then runs the installer (passive mode): it closes Voxophone and restarts it. */
  async function install() {
    if (busy) return;
    try {
      if (!ready) {
        let total = 0;
        let done = 0;
        progress = 0;
        await update.download((e) => {
          if (e.event === "Started") total = e.data.contentLength ?? 0;
          if (e.event === "Progress") done += e.data.chunkLength;
          if (total) progress = Math.round((done / total) * 100);
        });
        progress = null;
        ready = true;
      }
      // A call may have arrived during the download: then the button waits for the line to be free.
      if (!busy) await update.install();
    } catch (e) {
      progress = null;
      store.error = `Mise à jour impossible : ${e}`;
    }
  }
</script>

<div class="update">
  <strong>Voxophone {update.version} est disponible</strong>
  <small>Version actuelle : {update.currentVersion}. Voxophone redémarre pour terminer la mise à jour.</small>
  <div class="row">
    <button type="button" class="btn ghost" disabled={progress !== null} onclick={() => (store.update = null)}>Plus tard</button>
    <button type="button" class="btn primary" disabled={progress !== null || busy} title={busy ? "Impossible pendant un appel" : undefined} onclick={install}>
      {progress !== null ? `Téléchargement ${progress} %` : ready ? "Installer maintenant" : "Installer"}
    </button>
  </div>
</div>

<style>
  .update {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px 10px;
    border-radius: 10px;
    border: 1px solid rgba(var(--cyan-rgb), 0.45);
    background: linear-gradient(90deg, rgba(var(--cyan-rgb), 0.14), rgba(var(--accent-rgb), 0.06));
  }
  strong {
    font-size: 13px;
    color: var(--text);
  }
  small {
    font-size: 12px;
    color: var(--muted);
  }
  .row {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
    margin-top: 4px;
  }
</style>
