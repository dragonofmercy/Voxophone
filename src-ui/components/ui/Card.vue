<script setup lang="ts">
import type { HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

const props = withDefaults(defineProps<{ as?: "div" | "section"; class?: HTMLAttributes["class"] }>(), { as: "div" });
</script>

<template>
    <component :is="as" :class="cn('rounded-md border bg-card p-4', props.class)"><slot /></component>
</template>
