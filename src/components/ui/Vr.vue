<script setup lang="ts">
import type { HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

// Vertical separator between button groups (call strip action rows).
const props = defineProps<{ class?: HTMLAttributes["class"] }>();
</script>

<template>
    <span :class="cn('mx-0.5 my-1 w-px self-stretch bg-border', props.class)" aria-hidden="true"></span>
</template>
