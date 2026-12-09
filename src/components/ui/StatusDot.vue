<script setup lang="ts">
defineProps<{ tone: "ok" | "warn" | "danger" | "grey"; label: string }>();
</script>

<script lang="ts">
const TONES = { ok: "bg-ok", warn: "bg-warn", danger: "bg-danger", grey: "bg-grey" };
</script>

<template>
    <span class="size-2.25 shrink-0 rounded-full" :class="TONES[tone]" role="img" :aria-label="label" :title="label"></span>
</template>
