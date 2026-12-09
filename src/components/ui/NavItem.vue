<script setup lang="ts">
import type { Component } from "vue";

// Settings sidebar entry. Listeners fall through to the <button>.
defineProps<{ icon: Component; label: string; active: boolean }>();
</script>

<template>
    <button
        type="button"
        class="flex h-8.5 w-full cursor-pointer items-center gap-2.5 rounded-md border-0 px-2.5 text-left font-sans text-base text-text focus-visible:outline-none focus-visible:ring-3 focus-visible:ring-cyan/25"
        :class="active ? 'bg-white/8 font-semibold' : 'bg-transparent font-medium hover:bg-white/4'"
        :aria-current="active ? 'page' : undefined"
    >
        <component :is="icon" :size="16" class="shrink-0 text-muted" aria-hidden="true" />
        {{ label }}
    </button>
</template>
