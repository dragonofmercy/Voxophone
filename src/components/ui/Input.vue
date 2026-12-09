<script setup lang="ts">
import type { HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

// Text field. Attributes (type, placeholder, inputmode, aria-*, listeners) fall through to the <input>.
const model = defineModel<string>({ required: true });
const props = defineProps<{ class?: HTMLAttributes["class"] }>();
</script>

<template>
    <input
        v-model="model"
        :class="cn('h-8.5 rounded-md border border-input bg-input px-3 font-sans text-base font-medium text-text focus-visible:border-cyan focus-visible:outline-none focus-visible:ring-3 focus-visible:ring-cyan/15 disabled:text-muted', props.class)"
    />
</template>
