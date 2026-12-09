<script setup lang="ts">
import type { Component } from "vue";

// One settings line: icon, title and description on the left, the control (default slot) on the right.
// `as="label"` for a single control (clicking the title focuses or toggles it); the control still needs its own aria-label.
const { as = "div" } = defineProps<{ icon: Component; title: string; description?: string; as?: "div" | "label" }>();
</script>

<template>
    <component :is="as" class="flex min-h-15 items-center gap-3.5 px-4 py-2.5" :class="{ 'cursor-pointer': as === 'label' }">
        <component :is="icon" :size="16" class="shrink-0 text-muted" aria-hidden="true" />
        <span class="flex min-w-0 flex-1 flex-col gap-0.5">
            <span class="truncate">{{ title }}</span>
            <span v-if="description" class="text-sm text-muted">{{ description }}</span>
        </span>
        <slot />
    </component>
</template>
