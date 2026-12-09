<script setup lang="ts">
import type { HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

const props = defineProps<{ tone: StatusDotVariants["tone"]; label: string; class?: HTMLAttributes["class"] }>();
</script>

<script lang="ts">
import { cva, type VariantProps } from "class-variance-authority";

export const statusDotVariants = cva("size-2.25 shrink-0 rounded-full", {
    variants: { tone: { ok: "bg-ok", warn: "bg-warn", danger: "bg-danger", grey: "bg-grey" } },
});

export type StatusDotVariants = VariantProps<typeof statusDotVariants>;
</script>

<template>
    <span :class="cn(statusDotVariants({ tone }), props.class)" role="img" :aria-label="label" :title="label"></span>
</template>
