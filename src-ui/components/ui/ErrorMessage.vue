<script setup lang="ts">
import type { HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

// No margin of its own (only the paragraph default is cleared): each place sets the top margin it needs.
const props = defineProps<{ class?: HTMLAttributes["class"] }>();
</script>

<template>
    <p :class="cn('m-0 text-sm text-danger', props.class)" role="alert"><slot /></p>
</template>
