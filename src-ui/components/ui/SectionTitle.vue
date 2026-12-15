<script setup lang="ts">
import type { HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

// Section heading.
const props = defineProps<{ class?: HTMLAttributes["class"] }>();
</script>

<template>
    <h2 :class="cn('m-0 mb-1.5 text-2xs font-semibold uppercase tracking-[0.06em] text-muted', props.class)"><slot /></h2>
</template>
