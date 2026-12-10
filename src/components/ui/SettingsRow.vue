<script setup lang="ts">
import type { Component, HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";
import ErrorMessage from "./ErrorMessage.vue";

// One settings line: icon, title, description and error on the left, the control (default slot) on the right.
// `as="label"` for a single control (clicking the title focuses or toggles it); the control still needs its own aria-label.
const props = withDefaults(defineProps<{ icon: Component; title: string; description?: string; error?: string | null; as?: "div" | "label"; class?: HTMLAttributes["class"] }>(), { as: "div" });
</script>

<script lang="ts">
import { cva } from "class-variance-authority";

export const settingsRowVariants = cva("flex min-h-15 items-center gap-3.5 px-4 py-2.5", {
    variants: { as: { div: "", label: "cursor-pointer" } },
});
</script>

<template>
    <component :is="as" :class="cn(settingsRowVariants({ as }), props.class)">
        <component :is="icon" :size="16" class="shrink-0 text-muted" aria-hidden="true" />
        <span class="flex min-w-0 flex-1 flex-col gap-0.5">
            <span class="truncate">{{ title }}</span>
            <span v-if="description" class="text-sm text-muted">{{ description }}</span>
            <ErrorMessage v-if="error" class="selectable">{{ error }}</ErrorMessage>
        </span>
        <slot />
    </component>
</template>
