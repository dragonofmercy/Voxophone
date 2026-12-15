<script setup lang="ts">
import { Check } from "@lucide/vue";
import type { HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

// Checkbox with its label (default slot); the whole line is clickable. `class` goes to the label, other attributes to the hidden input.
defineOptions({ inheritAttrs: false });
const model = defineModel<boolean>({ required: true });
const props = defineProps<{ class?: HTMLAttributes["class"] }>();
</script>

<template>
    <label :class="cn('flex cursor-pointer items-center gap-2 self-start has-disabled:cursor-default has-disabled:opacity-50', props.class)">
        <span class="relative inline-flex shrink-0">
            <input v-bind="$attrs" v-model="model" type="checkbox" class="peer absolute h-px w-px opacity-0" />
            <span
                class="flex size-4 items-center justify-center rounded-sm border border-input bg-input text-transparent transition-colors peer-enabled:in-[label:hover]:border-accent/50 peer-checked:border-accent peer-checked:bg-accent/50 peer-checked:text-white peer-focus-visible:border-accent/50 peer-focus-visible:ring-3 peer-focus-visible:ring-accent/25"
            >
                <Check :size="12" :stroke-width="3" aria-hidden="true" />
            </span>
        </span>
        <slot />
    </label>
</template>
