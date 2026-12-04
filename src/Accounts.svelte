<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import AccountForm from "./lib/AccountForm.svelte";
  import { deleteAccount, setDefaultAccount } from "./lib/api";
  import ConfirmDialog from "./lib/ConfirmDialog.svelte";
  import { store } from "./lib/state.svelte";
  import type { Account } from "./lib/types";

  let removing = $state<Account | null>(null);

  onMount(() => {
    const unlisten = store.init();
    unlisten.catch(store.fail);
    return () =>
      unlisten.then(
        (f) => f(),
        () => {},
      );
  });

  const label = (a: Account) => a.displayName.trim() || a.extension;
  const busy = (key: string) => store.app.calls.some((c) => c.key === key) || store.app.waiting?.key === key;

  function remove() {
    const key = removing!.key;
    removing = null;
    store.run(deleteAccount(key));
  }
</script>

<main>
  <div class="accounts">
    {#each store.config.accounts as a (a.key)}
      <div class="account">
        <span class="name">{label(a)}</span>
        <div class="actions">
          <button type="button" class="btn ghost" onclick={() => store.editAccount(a)}>Modifier</button>
          <button type="button" class="btn danger" onclick={() => (removing = a)} disabled={busy(a.key)} title={busy(a.key) ? "Impossible pendant un appel sur ce compte" : undefined}>Supprimer</button>
          <!-- Never "no default": the current default cannot be unset, only another account picked. -->
          <button type="button" class="btn" class:primary={a.isDefault} aria-pressed={a.isDefault} disabled={a.isDefault} onclick={() => store.run(setDefaultAccount(a.key))}>Par défaut</button>
        </div>
      </div>
    {:else}
      {#if store.loaded}<p class="muted">Aucun compte configuré</p>{/if}
    {/each}
    <button type="button" class="btn add" onclick={() => store.editAccount()} disabled={!store.loaded}>Ajouter un compte</button>
  </div>

  {#if store.error && !store.form}<p class="error selectable" role="alert">{store.error}</p>{/if}
  <div class="buttons">
    <button type="button" class="btn ghost" onclick={() => getCurrentWindow().close().catch(store.fail)}>Fermer</button>
  </div>
</main>

{#if store.form}<AccountForm />{/if}
{#if removing}
  <ConfirmDialog title="Supprimer le compte" message="Supprimer le compte {label(removing)} ? Son mot de passe enregistré sera aussi supprimé." confirmLabel="Supprimer" onconfirm={remove} oncancel={() => (removing = null)} />
{/if}

<style>
  main {
    height: 100%;
    overflow-y: auto;
    padding: 14px;
    font-size: 13px;
  }
  .accounts {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .account {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--line);
  }
  .name {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .actions {
    display: flex;
    gap: 4px;
  }
  .actions .btn {
    height: 28px;
    padding: 0 8px;
    font-size: 12px;
  }
  .add {
    align-self: flex-start;
  }
  .muted {
    margin: 4px 0 0;
    color: var(--muted);
    font-size: 12px;
  }
</style>
