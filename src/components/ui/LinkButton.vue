<script setup lang="ts">
// A button that reads as a text link (secondary actions in footers). Attributes fall through to the <button>.
</script>

<template>
    <button
        type="button"
        class="cursor-pointer border-0 bg-transparent p-0 font-sans text-2xs font-medium text-accent-hi underline-offset-2 hover:enabled:underline focus-visible:underline focus-visible:outline-1 focus-visible:outline-cyan disabled:cursor-default disabled:opacity-50"
    >
        <slot />
    </button>
</template>
