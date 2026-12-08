<script setup lang="ts">
import { t } from "../lib/i18n";
import Button from "./ui/Button.vue";

const emit = defineEmits<{ key: [key: string] }>();

const KEYS = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "*", "0", "#"];
</script>

<template>
  <div class="grid flex-none grid-cols-3 gap-1" role="group" :aria-label="t('common.keypad')">
    <Button v-for="k in KEYS" :key="k" variant="ghost" size="key" class="justify-center" @click="emit('key', k)">{{ k }}</Button>
  </div>
</template>
