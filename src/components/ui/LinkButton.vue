<script setup lang="ts">
import type { HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

// A button that reads as a text link (secondary actions in footers). Attributes fall through to the <button>.
const props = defineProps<{ class?: HTMLAttributes["class"] }>();
</script>

<template>
    <button
        type="button"
        :class="
            cn(
                'cursor-pointer border-0 bg-transparent p-0 font-sans text-2xs font-medium text-accent-hi underline-offset-2 hover:enabled:underline focus-visible:underline focus-visible:outline-1 focus-visible:outline-cyan disabled:cursor-default disabled:opacity-50',
                props.class,
            )
        "
    >
        <slot />
    </button>
</template>
