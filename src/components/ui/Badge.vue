<script setup lang="ts">
// Notification counter on the top-right corner of its parent, which must be `relative`. Hidden at 0; decorative: the parent's accessible name carries the count.
const { count, max = 9 } = defineProps<{ count: number; max?: number }>();
</script>

<template>
    <span v-if="count > 0" class="pointer-events-none absolute -top-1.5 -right-1.5 h-4 min-w-4 rounded-full bg-[#dc2626] px-1 text-center text-2xs leading-4 font-semibold text-white" aria-hidden="true">{{ count > max ? `${max}+` : count }}</span>
</template>
