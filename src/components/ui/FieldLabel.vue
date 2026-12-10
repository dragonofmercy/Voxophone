<script setup lang="ts">
import type { HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

const props = defineProps<{ class?: HTMLAttributes["class"] }>();
</script>

<template>
    <span :class="cn('mb-1.5 block text-sm font-medium text-muted', props.class)"><slot /></span>
</template>
