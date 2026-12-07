<script setup lang="ts">
import { onMounted, useTemplateRef } from "vue";

// Modal from the start: unmounting it closes it. Escape emits `cancel` and leaves the closing to the parent.
const emit = defineEmits<{ cancel: [] }>();
const dialog = useTemplateRef("dialog");

onMounted(() => dialog.value!.showModal());
</script>

<template>
  <!-- Sized for the 320 px window. -->
  <dialog ref="dialog" class="max-h-[calc(100vh-16px)] w-[calc(100vw-16px)] select-none rounded-xl border border-line2 bg-panel p-3.5 text-base text-text shadow-[0_20px_50px_rgba(0,0,0,0.6)] backdrop:bg-black/55" @cancel.prevent="emit('cancel')">
    <slot />
  </dialog>
</template>
