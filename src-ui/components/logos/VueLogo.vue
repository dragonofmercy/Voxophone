<script setup lang="ts">
// Vue logo in its brand colours, same props as a Lucide icon where it stands in for one.
withDefaults(defineProps<{ size?: number }>(), { size: 24 });
</script>

<template>
    <svg :width="size" :height="size" viewBox="0 0 256 221" xmlns="http://www.w3.org/2000/svg">
        <path d="M204.8 0H256L128 220.8L0 0h97.92L128 51.2L157.44 0h47.36Z" fill="#41B883" />
        <path d="m0 0l128 220.8L256 0h-51.2L128 132.48L50.56 0H0Z" fill="#41B883" />
        <path d="M50.56 0L128 133.12L204.8 0h-47.36L128 51.2L97.92 0H50.56Z" fill="#35495E" />
    </svg>
</template>
