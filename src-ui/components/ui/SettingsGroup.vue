<script setup lang="ts">
import type { HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

// Settings card: an optional heading above, rows (SettingsRow) separated by lines.
const props = defineProps<{ heading?: string; class?: HTMLAttributes["class"] }>();
</script>

<template>
    <section :class="cn('mb-5', props.class)">
        <h2 v-if="heading" class="m-0 mb-2 text-sm font-medium text-muted">{{ heading }}</h2>
        <div class="divide-y divide-dr rounded-md border bg-card"><slot /></div>
    </section>
</template>
