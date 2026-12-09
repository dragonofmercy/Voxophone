<script setup lang="ts">
import type { Component, HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

// Settings sidebar entry. Listeners fall through to the <button>.
const props = defineProps<{ icon: Component; label: string; active: boolean; class?: HTMLAttributes["class"] }>();
</script>

<script lang="ts">
import { cva } from "class-variance-authority";

export const navItemVariants = cva("flex h-8.5 w-full cursor-pointer items-center gap-2.5 rounded-md border-0 px-2.5 text-left font-sans text-base text-text focus-visible:outline-none focus-visible:ring-3 focus-visible:ring-cyan/25", {
    variants: { active: { true: "bg-white/8 font-semibold", false: "bg-transparent font-medium hover:bg-white/4" } },
});
</script>

<template>
    <button type="button" :class="cn(navItemVariants({ active }), props.class)" :aria-current="active ? 'page' : undefined">
        <component :is="icon" :size="16" class="shrink-0 text-muted" aria-hidden="true" />
        {{ label }}
    </button>
</template>
