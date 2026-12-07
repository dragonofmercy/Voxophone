<script setup lang="ts">
import Button from "./ui/Button.vue";

const emit = defineEmits<{ key: [key: string] }>();

const KEYS = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "*", "0", "#"];
</script>

<template>
  <div class="mt-2 grid grid-cols-3 gap-1.5">
    <Button v-for="k in KEYS" :key="k" variant="ghost" size="key" class="justify-center" @click="emit('key', k)">{{ k }}</Button>
  </div>
</template>
