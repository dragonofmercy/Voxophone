<script setup lang="ts">
import { ArrowLeft } from "@lucide/vue";
import Button from "./Button.vue";

// Content pane of the settings window: fixed title (with a back arrow when `backLabel` is set), scrolling body, optional fixed footer.
defineProps<{ title?: string; backLabel?: string }>();
const emit = defineEmits<{ back: [] }>();
</script>

<template>
  <main class="flex min-w-0 flex-1 flex-col">
    <header class="flex flex-none items-center gap-2 px-4 pt-4 pb-5">
      <Button v-if="backLabel" variant="ghost" size="icon" class="border-transparent" :title="backLabel" :aria-label="backLabel" @click="emit('back')"><ArrowLeft :size="18" aria-hidden="true" /></Button>
      <h1 class="m-0 text-[22px] font-semibold">{{ title }}</h1>
    </header>
    <div class="min-h-0 flex-1 overflow-y-auto px-4 pb-4"><slot /></div>
    <footer v-if="$slots.footer" class="flex flex-none items-center gap-2 border-t border-line px-4 py-3"><slot name="footer" /></footer>
  </main>
</template>
