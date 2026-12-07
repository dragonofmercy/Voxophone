<script setup lang="ts">
const { as = "div" } = defineProps<{ as?: "div" | "section" }>();
</script>

<template>
  <component :is="as" class="rounded-xl border border-line bg-[linear-gradient(180deg,rgba(18,38,66,0.78),rgba(11,26,47,0.78))] p-3"><slot /></component>
</template>
