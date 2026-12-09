<script setup lang="ts">
import { ArrowLeft } from "@lucide/vue";
import type { HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";
import Button from "./Button.vue";

// Content pane of the settings window: fixed title (with a back arrow when `backLabel` is set), scrolling body.
const props = defineProps<{ title?: string; backLabel?: string; class?: HTMLAttributes["class"] }>();
const emit = defineEmits<{ back: [] }>();
</script>

<template>
    <main :class="cn('flex min-w-0 flex-1 flex-col', props.class)">
        <header class="flex flex-none items-center gap-2 p-4 h-16">
            <Button v-if="backLabel" variant="ghost" size="icon" class="border-transparent" :title="backLabel" :aria-label="backLabel" @click="emit('back')"><ArrowLeft :size="18" aria-hidden="true" /></Button>
            <h1 class="m-0 text-lg font-semibold">{{ title }}</h1>
        </header>
        <div class="min-h-0 flex-1 overflow-y-auto px-4 pb-4"><slot /></div>
    </main>
</template>
