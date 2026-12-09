<script setup lang="ts">
import type { HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

// Notification counter on the top-right corner of its parent, which must be `relative`. Hidden at 0; decorative: the parent's accessible name carries the count.
const props = withDefaults(defineProps<{ count: number; max?: number; class?: HTMLAttributes["class"] }>(), { max: 9 });
</script>

<template>
    <span v-if="count > 0" :class="cn('pointer-events-none absolute -top-1.5 -right-1.5 h-4 min-w-4 rounded-full bg-[#dc2626] px-1 text-center text-2xs leading-4 font-semibold text-white', props.class)" aria-hidden="true">{{
        count > max ? `${max}+` : count
    }}</span>
</template>
