<script setup lang="ts">
const { as = "div" } = defineProps<{ as?: "div" | "section" }>();
</script>

<template>
    <component :is="as" class="rounded-md border bg-card p-4"><slot /></component>
</template>
