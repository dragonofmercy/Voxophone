<script setup lang="ts">
// Wallo's button. Attributes (disabled, aria-*, title, autofocus, listeners) fall through to the <button>.
const { variant = "default", size = "md", type = "button" } = defineProps<{ variant?: "default" | "primary" | "ok" | "ghost" | "on" | "danger"; size?: "md" | "sm" | "icon" | "compact" | "tight" | "key"; type?: "button" | "submit" }>();
</script>

<script lang="ts">
const ACCENT_HOVER = "hover:enabled:border-accent hover:enabled:ring-accent/14";

// Border, background, text and hover colours live in the variant: utilities of one property must not come from two places.
const VARIANTS = {
  default: `border-line2 bg-[rgba(15,32,58,0.9)] text-text ${ACCENT_HOVER}`,
  primary: `border-accent-hi bg-accent text-white ${ACCENT_HOVER}`,
  ok: `border-ok bg-ok text-[#0a1422] ${ACCENT_HOVER}`,
  ghost: `border-line2 bg-transparent text-muted hover:enabled:bg-white/4 hover:enabled:text-text ${ACCENT_HOVER}`,
  /** A pressed ghost toggle (call panel). */
  on: `border-accent bg-accent/24 text-text hover:enabled:bg-white/4 ${ACCENT_HOVER}`,
  danger: "border-[rgba(248,113,113,0.35)] bg-[rgba(127,29,29,0.18)] text-[#fca5a5] hover:enabled:border-danger hover:enabled:bg-[rgba(127,29,29,0.28)] hover:enabled:ring-[rgba(248,113,113,0.14)]",
};

// Height, horizontal padding and font size.
const SIZES = {
  md: "h-8.5 px-3.5 text-base",
  /** Account actions, BLF list rows. */
  sm: "h-7 px-2 text-sm",
  /** Icon-only buttons of the top bar. */
  icon: "h-8.5 px-2.25 text-base",
  /** Dial pad row. */
  compact: "h-8.5 px-3 text-base",
  /** Transfer buttons, BLF add button. */
  tight: "h-8.5 px-2 text-base",
  /** Compact keypad digits of the call strip (30x24 with the border). */
  key: "h-5.5 w-7 px-0 text-sm",
};
</script>

<template>
  <button
    :type="type"
    class="inline-flex cursor-pointer items-center gap-2 whitespace-nowrap rounded-md border font-sans font-semibold transition-[border-color,box-shadow,background] hover:enabled:ring-3 focus-visible:border-cyan focus-visible:outline-none focus-visible:ring-3 focus-visible:ring-cyan/25 disabled:cursor-default disabled:opacity-50"
    :class="[VARIANTS[variant], SIZES[size]]"
  >
    <slot />
  </button>
</template>
