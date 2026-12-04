<script lang="ts">
  import { onMount } from "svelte";
  import { saveAccount } from "./api";
  import BlfEditor from "./BlfEditor.svelte";
  import { store } from "./state.svelte";

  // store.form is already a copy: edits stay local until saved.
  const a = store.form!;
  const isNew = !a.key;

  let auth = $state(a.authUser ?? "");
  // Never prefilled, never logged: blank on edit keeps the stored password.
  let password = $state("");
  let dialog: HTMLDialogElement;

  onMount(() => dialog.showModal());

  function close() {
    store.error = null;
    store.form = null;
  }

  function check() {
    if (!/^\d+$/.test(a.extension.trim())) return "Le poste est obligatoire et ne doit contenir que des chiffres.";
    if (isNew && !password) return "Le mot de passe est obligatoire.";
    if (!a.server.trim()) return "Le serveur est obligatoire.";
    if (!a.pickupPrefix.trim()) return "Le préfixe d'interception est obligatoire.";
    return null;
  }

  function submit(e: SubmitEvent) {
    e.preventDefault();
    store.error = check();
    if (store.error) return;
    const account = { ...$state.snapshot(a), displayName: a.displayName.trim(), extension: a.extension.trim(), authUser: auth.trim() || null, server: a.server.trim(), pickupPrefix: a.pickupPrefix.trim() };
    const before = new Set(store.config.accounts.map((x) => x.key));
    saveAccount(account, password || null).then(close, (err) => {
      store.fail(err);
      // A new account can be saved even though its password was not: switch the form to it, so a retry updates it instead of adding a duplicate.
      if (isNew)
        store.reloadConfig().then((c) => {
          const added = c?.accounts.find((x) => !before.has(x.key));
          if (added) a.key = added.key;
          store.fail(err);
        });
    });
  }
</script>

<dialog bind:this={dialog} oncancel={(e) => (e.preventDefault(), close())}>
  <form onsubmit={submit} novalidate>
    <h2>{isNew ? "Nouveau compte" : "Modifier le compte"}</h2>
    <label>
      <span class="lbl">Nom affiché</span>
      <input class="field" bind:value={a.displayName} autocomplete="off" />
    </label>
    <label>
      <span class="lbl">Poste</span>
      <input class="field" bind:value={a.extension} inputmode="numeric" autocomplete="off" required />
    </label>
    <label>
      <span class="lbl">Mot de passe</span>
      <input class="field" type="password" bind:value={password} placeholder={isNew ? "" : "Inchangé"} autocomplete="new-password" required={isNew} />
    </label>
    <label>
      <span class="lbl">Serveur</span>
      <input class="field" bind:value={a.server} autocomplete="off" required />
    </label>
    <details>
      <summary>Avancé</summary>
      <label>
        <span class="lbl">Identifiant d'authentification</span>
        <input class="field" bind:value={auth} placeholder={a.extension.trim() || "Poste"} autocomplete="off" />
      </label>
      <label>
        <span class="lbl">Préfixe d'interception</span>
        <input class="field" bind:value={a.pickupPrefix} autocomplete="off" required />
      </label>
    </details>
    <section>
      <h2>Postes supervisés</h2>
      <BlfEditor bind:blf={a.blf} />
    </section>
    {#if store.error}<p class="error selectable" role="alert">{store.error}</p>{/if}
    <div class="buttons">
      <button type="button" class="btn ghost" onclick={close}>Annuler</button>
      <button type="submit" class="btn primary">Enregistrer</button>
    </div>
  </form>
</dialog>

<style>
  form,
  details {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  input {
    width: 100%;
  }
  summary {
    color: var(--muted);
    cursor: pointer;
  }
  details[open] summary {
    margin-bottom: 10px;
  }
  section {
    margin-top: 4px;
  }
</style>
