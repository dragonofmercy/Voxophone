<script lang="ts">
  import { ChevronDown, ChevronUp, Plus, X } from "@lucide/svelte";
  // shortcut: the name is stored inline as "<ext>|<name>"; move to a struct if more fields come.
  let { blf = $bindable() }: { blf: string[] } = $props();

  let ext = $state("");
  let name = $state("");
  let error = $state("");

  const extOf = (entry: string) => entry.split("|")[0].trim();
  const nameOf = (entry: string) => entry.split("|")[1]?.trim() ?? "";

  function add() {
    const e = ext.trim();
    // A "|" in the name would cut it at the next read.
    const n = name.trim().replaceAll("|", " ");
    if (!/^\d+$/.test(e)) error = "Le poste ne doit contenir que des chiffres.";
    else if (blf.some((b) => extOf(b) === e)) error = `Le poste ${e} est déjà dans la liste.`;
    else {
      blf.push(n ? `${e}|${n}` : e);
      ext = name = error = "";
    }
  }

  function move(i: number, by: number) {
    [blf[i], blf[i + by]] = [blf[i + by], blf[i]];
  }

  // Enter in the fields adds the line instead of submitting the account form.
  function enter(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      add();
    }
  }
</script>

<div class="blf">
  {#each blf as entry, i}
    <div class="row">
      <span class="text"><strong>{extOf(entry)}</strong> {nameOf(entry)}</span>
      <button type="button" class="btn ghost icon" onclick={() => move(i, -1)} disabled={i === 0} aria-label="Monter {extOf(entry)}" title="Monter"><ChevronUp size={14} aria-hidden="true" /></button>
      <button type="button" class="btn ghost icon" onclick={() => move(i, 1)} disabled={i === blf.length - 1} aria-label="Descendre {extOf(entry)}" title="Descendre"><ChevronDown size={14} aria-hidden="true" /></button>
      <button type="button" class="btn danger icon" onclick={() => blf.splice(i, 1)} aria-label="Retirer {extOf(entry)}" title="Retirer"><X size={14} aria-hidden="true" /></button>
    </div>
  {:else}
    <p class="empty">Aucun poste supervisé</p>
  {/each}
  <div class="add">
    <input class="field ext" bind:value={ext} onkeydown={enter} placeholder="Poste" aria-label="Poste à superviser" inputmode="numeric" autocomplete="off" />
    <input class="field name" bind:value={name} onkeydown={enter} placeholder="Nom (facultatif)" aria-label="Nom du poste" autocomplete="off" />
    <button type="button" class="btn icon" onclick={add} disabled={!ext.trim()} aria-label="Ajouter le poste" title="Ajouter"><Plus size={14} aria-hidden="true" /></button>
  </div>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>

<style>
  .blf {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .row,
  .add {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .text {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .btn.icon {
    height: 28px;
    padding: 0 8px;
    font-size: 11px;
  }
  .add .btn.icon {
    height: 34px;
    font-size: 15px;
  }
  .ext {
    width: 70px;
  }
  .name {
    flex: 1;
    min-width: 0;
  }
  .empty {
    margin: 0;
    color: var(--muted);
  }
</style>
