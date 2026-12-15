<script setup lang="ts">
import type { HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

// Two-segment toggle for a boolean (`on` | `off` texts; off shows in red), the height of an Input. `label` is the group's accessible name.
// The segments share the width: `class="w-full"` stretches them.
const model = defineModel<boolean>({ required: true });
const props = defineProps<{ label: string; on: string; off: string; class?: HTMLAttributes["class"] }>();
</script>

<template>
    <div role="radiogroup" :aria-label="label" :class="cn('relative inline-flex h-8.5 gap-0.5 rounded-md border border-input bg-input p-0.5', props.class)">
        <!-- The highlight slides under the picked segment (each one is half the width less the 2px padding and gap). -->
        <span
            class="absolute top-0.5 bottom-0.5 left-0.5 w-[calc(50%-3px)] rounded-sm transition-[translate,background-color] duration-200 motion-reduce:transition-none"
            :class="model ? 'bg-accent/50' : 'translate-x-[calc(100%+2px)] bg-danger/50'"
            aria-hidden="true"
        ></span>
        <button
            v-for="c in [
                { value: true, text: on },
                { value: false, text: off },
            ]"
            :key="String(c.value)"
            type="button"
            role="radio"
            :aria-checked="model === c.value"
            class="relative min-w-12 flex-1 cursor-pointer rounded-sm border-0 bg-transparent px-3 font-sans text-sm font-medium transition-colors duration-200 focus-visible:outline-1 focus-visible:outline-accent/50"
            :class="model === c.value ? 'text-white' : 'text-muted hover:text-text'"
            @click="model = c.value"
        >
            {{ c.text }}
        </button>
    </div>
</template>
