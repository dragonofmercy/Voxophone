<script setup lang="ts">
import { onMounted, useTemplateRef, type HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

// Modal from the start: unmounting it closes it. Escape emits `cancel` and leaves the closing to the parent.
const props = defineProps<{ class?: HTMLAttributes["class"] }>();
const emit = defineEmits<{ cancel: [] }>();
const dialog = useTemplateRef("dialog");

onMounted(() => dialog.value!.showModal());
</script>

<template>
    <!-- Teleported: a dialog (often a form) must not end up nested in a form of its caller. showModal puts it in the top layer anyway. -->
    <Teleport to="body">
        <dialog
            ref="dialog"
            :class="cn('max-h-[calc(100vh-16px)] w-100 max-w-[calc(100vw-16px)] select-none rounded-xl border bg-card p-3.5 text-base text-text shadow-[0_20px_50px_rgba(0,0,0,0.6)] backdrop:bg-black/55', props.class)"
            @cancel.prevent="emit('cancel')"
        >
            <slot />
        </dialog>
    </Teleport>
</template>
