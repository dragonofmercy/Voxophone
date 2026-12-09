<script setup lang="ts">
import type { HTMLAttributes } from "vue";
import { t } from "../../lib/i18n";
import { cn } from "../../lib/utils";

// Two-segment Oui | Non toggle for a boolean, the height of an Input. `label` is the group's accessible name.
const model = defineModel<boolean>({ required: true });
const props = defineProps<{ label: string; class?: HTMLAttributes["class"] }>();
const CHOICES = [
    { value: true, key: "common.yes" },
    { value: false, key: "common.no" },
] as const;
</script>

<template>
    <div role="radiogroup" :aria-label="label" :class="cn('inline-flex h-8.5 gap-0.5 rounded-md border border-input bg-input p-0.5', props.class)">
        <button
            v-for="c in CHOICES"
            :key="c.key"
            type="button"
            role="radio"
            :aria-checked="model === c.value"
            class="min-w-12 cursor-pointer rounded-sm border-0 px-3 font-sans text-sm font-medium transition-colors focus-visible:outline-1 focus-visible:outline-accent/50"
            :class="model === c.value ? 'bg-accent/50 text-white' : 'bg-transparent text-muted hover:text-text'"
            @click="model = c.value"
        >
            {{ t(c.key) }}
        </button>
    </div>
</template>
