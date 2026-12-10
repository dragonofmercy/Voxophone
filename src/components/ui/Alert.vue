<script setup lang="ts">
import { CircleAlert, CircleCheck, Info, TriangleAlert } from "@lucide/vue";
import type { HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

// Message box: tinted border and background, the variant's icon, an optional title and the text (default slot).
// error and warning are announced at once (role alert), success and info politely (role status).
const props = withDefaults(defineProps<{ variant?: AlertVariants["variant"]; title?: string; class?: HTMLAttributes["class"] }>(), { variant: "info" });

const ICONS = { success: CircleCheck, error: CircleAlert, warning: TriangleAlert, info: Info };
</script>

<script lang="ts">
import { cva, type VariantProps } from "class-variance-authority";

export const alertVariants = cva("flex gap-2.5 rounded-md border px-3.5 py-2.5 text-sm", {
    variants: {
        variant: {
            success: "border-ok/30 bg-ok/10 text-ok",
            error: "border-danger/30 bg-danger/10 text-danger",
            warning: "border-warn/30 bg-warn/10 text-warn",
            info: "border-accent/40 bg-accent/10 text-accent-hi",
        },
    },
});

export type AlertVariants = VariantProps<typeof alertVariants>;
</script>

<template>
    <div :class="cn(alertVariants({ variant }), props.class)" :role="variant === 'error' || variant === 'warning' ? 'alert' : 'status'">
        <component :is="ICONS[variant ?? 'info']" :size="16" class="mt-px shrink-0" aria-hidden="true" />
        <div class="flex min-w-0 flex-col gap-0.5">
            <span v-if="title" class="font-semibold">{{ title }}</span>
            <span class="text-text"><slot /></span>
        </div>
    </div>
</template>
