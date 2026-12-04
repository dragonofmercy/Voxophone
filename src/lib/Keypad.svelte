<script lang="ts">
  let { onkey }: { onkey: (key: string) => void } = $props();

  const KEYS = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "*", "0", "#"];
</script>

<div class="keypad">
  {#each KEYS as k (k)}
    <button type="button" class="btn ghost" onclick={() => onkey(k)}>{k}</button>
  {/each}
</div>

<style>
  .keypad {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
    margin-top: 8px;
  }
  .keypad .btn {
    justify-content: center;
    font-size: 15px;
  }
</style>
