<script setup lang="ts">
import { ChevronRight } from "@lucide/vue";
import { useId, type HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

// Collapsible section (replaces <details>, whose marker cannot be styled): a header button, the content kept mounted while closed.
const open = defineModel<boolean>("open", { default: false });
const props = defineProps<{ title: string; class?: HTMLAttributes["class"] }>();
const id = useId();
</script>

<template>
    <div :class="cn('flex flex-col', props.class)">
        <button
            type="button"
            class="flex cursor-pointer items-center gap-1.5 self-start rounded-md border-0 bg-transparent p-0 font-sans text-base font-medium text-muted hover:text-text focus-visible:outline-1 focus-visible:outline-accent/50"
            :aria-expanded="open"
            :aria-controls="id"
            @click="open = !open"
        >
            <ChevronRight :size="14" class="transition-transform" :class="{ 'rotate-90': open }" aria-hidden="true" />
            {{ title }}
        </button>
        <div v-show="open" :id="id" class="mt-2.5"><slot /></div>
    </div>
</template>
