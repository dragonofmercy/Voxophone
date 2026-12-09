<script setup lang="ts">
import type { HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

// Wallo's button. A `class` passed in is merged over the variant (cn), other attributes (disabled, aria-*, title, autofocus, listeners) fall through to the <button>.
const props = withDefaults(defineProps<{ variant?: ButtonVariants["variant"]; size?: ButtonVariants["size"]; type?: "button" | "submit"; class?: HTMLAttributes["class"] }>(), { variant: "default", size: "md", type: "button" });
</script>

<script lang="ts">
import { cva, type VariantProps } from "class-variance-authority";

export const buttonVariants = cva(
    "inline-flex cursor-pointer items-center gap-2 whitespace-nowrap rounded-md border font-sans font-semibold transition-[border-color,box-shadow,background] focus-visible:border-accent/50 focus-visible:outline-none disabled:cursor-default disabled:opacity-50",
    {
        variants: {
            // Border, background, text and hover colours.
            variant: {
                default: "border bg-card text-text hover:enabled:border-accent/75 hover:enabled:bg-accent/50 hover:enabled:active:bg-accent/75",
                primary: "border-accent/50 bg-accent/25 text-white hover:enabled:border-accent/75 hover:enabled:bg-accent/75 hover:enabled:active:bg-accent/90",
                ghost: "border border-transparent bg-transparent text-muted hover:enabled:bg-white/4 hover:enabled:text-text hover:enabled:active:bg-white/10",
                /** A pressed toggle (call panel). */
                on: "border-accent/50 bg-accent/50 text-text hover:enabled:bg-accent/75",
                danger: "border-danger/25 bg-danger/15 text-danger hover:enabled:bg-danger/30 hover:enabled:border-danger/40 hover:enabled:active:bg-danger/40",
            },
            // Height, horizontal padding and font size.
            size: {
                md: "h-8.5 px-3.5 text-base",
                /** Account actions, hotkey add button. */
                sm: "h-7 px-2 text-sm",
                /** Icon-only buttons of the top bar. */
                icon: "h-8.5 px-2.25 text-base",
                /** Dial pad row. */
                compact: "h-8.5 px-3 text-base",
                /** Transfer buttons. */
                tight: "h-8.5 ps-2 pe-3 text-base",
                /** Hotkey tiles. */
                tile: "h-8 px-2 text-base",
                /** Compact keypad digits of the call strip (30x24 with the border), hotkey remove cross. */
                key: "h-5.5 w-7 px-0 text-sm",
            },
        },
    },
);

export type ButtonVariants = VariantProps<typeof buttonVariants>;
</script>

<template>
    <button :type="type" :class="cn(buttonVariants({ variant, size }), props.class)">
        <slot />
    </button>
</template>
