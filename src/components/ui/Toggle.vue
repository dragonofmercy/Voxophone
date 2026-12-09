<script setup lang="ts">
import type { HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

// Two-segment toggle for a boolean (`on` | `off` texts), the height of an Input. `label` is the group's accessible name.
// The segments share the width: `class="w-full"` stretches them.
const model = defineModel<boolean>({ required: true });
const props = defineProps<{ label: string; on: string; off: string; class?: HTMLAttributes["class"] }>();
</script>

<template>
    <div role="radiogroup" :aria-label="label" :class="cn('inline-flex h-8.5 gap-0.5 rounded-md border border-input bg-input p-0.5', props.class)">
        <button
            v-for="c in [
                { value: true, text: on },
                { value: false, text: off },
            ]"
            :key="String(c.value)"
            type="button"
            role="radio"
            :aria-checked="model === c.value"
            class="min-w-12 flex-1 cursor-pointer rounded-sm border-0 px-3 font-sans text-sm font-medium transition-colors focus-visible:outline-1 focus-visible:outline-accent/50"
            :class="model === c.value ? 'bg-accent/50 text-white' : 'bg-transparent text-muted hover:text-text'"
            @click="model = c.value"
        >
            {{ c.text }}
        </button>
    </div>
</template>
