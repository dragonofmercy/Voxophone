<script lang="ts">
  // Wallo's Select (without icons): a native select does not follow the dark theme.
  let { value = $bindable(), options, label: name }: { value: string; options: { value: string; label: string }[]; label: string } = $props();
  let open = $state(false);
  let root: HTMLDivElement;

  const label = $derived(options.find((o) => o.value === value)?.label ?? "");

  // The window clips anything outside it: open upward when the list does not fit below.
  let up = $state(false);
  function toggle() {
    if (!open) {
      const r = root.getBoundingClientRect();
      const need = Math.min(options.length * 32 + 16, 210);
      up = window.innerHeight - r.bottom < need && r.top > window.innerHeight - r.bottom;
    }
    open = !open;
  }

  function pick(v: string) {
    value = v;
    open = false;
  }

  // Escape closes the list only, not the dialog around it.
  function key(e: KeyboardEvent) {
    if (open && e.key === "Escape") {
      e.preventDefault();
      open = false;
    }
  }
</script>

<svelte:window onclick={(e) => open && !root.contains(e.target as Node) && (open = false)} onkeydown={key} />

<div class="select" bind:this={root}>
  <button type="button" class="field current" onclick={toggle} aria-label={name} aria-haspopup="listbox" aria-expanded={open}>
    <span class="label">{label}</span>
    <span class="caret" class:open aria-hidden="true"></span>
  </button>
  {#if open}
    <div class="list" role="listbox" aria-label={name} class:up>
      {#each options as o (o.value)}
        <button type="button" role="option" aria-selected={o.value === value} class:active={o.value === value} onclick={() => pick(o.value)}>{o.label}</button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .select {
    position: relative;
    min-width: 0;
  }
  .current {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 10px 0 12px;
    cursor: pointer;
    text-align: left;
  }
  .label {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .caret {
    width: 7px;
    height: 7px;
    margin-top: -4px;
    border-right: 2px solid var(--muted);
    border-bottom: 2px solid var(--muted);
    transform: rotate(45deg);
    transition: transform 0.15s;
  }
  .caret.open {
    margin-top: 4px;
    transform: rotate(225deg);
  }
  .list {
    position: absolute;
    z-index: 20;
    left: 0;
    right: 0;
    top: 38px;
    max-height: 200px;
    overflow-y: auto;
    padding: 5px;
    background: #0d1f38;
    border: 1px solid var(--line2);
    border-radius: 10px;
    box-shadow: 0 14px 34px rgba(0, 0, 0, 0.55);
  }
  .list.up {
    top: auto;
    bottom: 38px;
  }
  .list button {
    width: 100%;
    display: block;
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
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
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
