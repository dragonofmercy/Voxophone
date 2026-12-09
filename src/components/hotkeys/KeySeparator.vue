<script setup lang="ts">
import type { Hotkey } from "../../lib/types";
import SectionTitle from "../ui/SectionTitle.vue";

// A title cell, not clickable (accountKey: passed to every kind by the grid, unused here).
defineProps<{ hotkey: Hotkey; accountKey: string }>();
</script>

<template>
    <SectionTitle class="m-0 flex h-8 items-end truncate px-1 pb-1">{{ hotkey.name }}</SectionTitle>
</template>
