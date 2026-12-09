<script setup lang="ts">
// Text field. Attributes (type, placeholder, inputmode, aria-*, listeners) fall through to the <input>.
const model = defineModel<string>({ required: true });
</script>

<template>
    <input v-model="model" class="h-8.5 rounded-md border border-input bg-input px-3 font-sans text-base font-medium text-text focus-visible:border-cyan focus-visible:outline-none focus-visible:ring-3 focus-visible:ring-cyan/15 disabled:text-muted" />
</template>
