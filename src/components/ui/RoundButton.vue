<script setup lang="ts">
// Big round button of the call strip (call, answer, hang up). Attributes (disabled, aria-*, title, listeners) fall through to the <button>.
const { variant, type = "button" } = defineProps<{ variant: "ok" | "danger"; type?: "button" | "submit" }>();
</script>

<script lang="ts">
const VARIANTS = { ok: "bg-ok text-[#0a1422]", danger: "bg-[#dc2626] text-white" };
</script>

<template>
  <button
    :type="type"
    class="inline-flex size-14 flex-none cursor-pointer items-center justify-center rounded-full border-0 p-0 transition-[box-shadow] hover:enabled:ring-3 hover:enabled:ring-white/14 focus-visible:outline-none focus-visible:ring-3 focus-visible:ring-cyan/40 disabled:cursor-default disabled:opacity-50"
    :class="VARIANTS[variant]"
  >
    <slot />
  </button>
</template>
