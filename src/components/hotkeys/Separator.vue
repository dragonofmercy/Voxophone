<script setup lang="ts">
import type { Hotkey } from "../../lib/types";
import SectionTitle from "../ui/SectionTitle.vue";

// A title cell, not clickable. The grid also passes accountKey, unused here: not set as an attribute on the heading.
defineOptions({ inheritAttrs: false });
defineProps<{ hotkey: Hotkey }>();
</script>

<template>
    <SectionTitle class="m-0 flex h-8 items-end truncate px-1 pb-1">{{ hotkey.name }}</SectionTitle>
</template>
