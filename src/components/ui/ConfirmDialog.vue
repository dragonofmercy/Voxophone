<script setup lang="ts">
import Button from "./Button.vue";
import Dialog from "./Dialog.vue";
import SectionTitle from "./SectionTitle.vue";
import { t } from "../../lib/i18n";

// Always titled "Demande de confirmation": `message` is the question, `detail` (optional) its consequences, muted below.
defineProps<{ message: string; detail?: string; confirmLabel: string }>();
const emit = defineEmits<{ confirm: []; cancel: [] }>();
</script>

<template>
    <Dialog @cancel="emit('cancel')">
        <div class="mb-4 text-base font-semibold uppercase text-muted">{{ t("common.confirmTitle") }}</div>
        <p class="m-0">{{ message }}</p>
        <p v-if="detail" class="m-0 mt-2 text-sm text-muted">{{ detail }}</p>
        <div class="mt-6 flex justify-between gap-2">
            <!-- Focus on Annuler: a reflex Enter must not confirm. showModal honours autofocus. -->
            <Button autofocus @click="emit('cancel')">{{ t("common.cancel") }}</Button>
            <Button variant="danger" @click="emit('confirm')">{{ confirmLabel }}</Button>
        </div>
    </Dialog>
</template>
