<script setup lang="ts">
import Button from "./Button.vue";
import Dialog from "./Dialog.vue";
import SectionTitle from "./SectionTitle.vue";
import { t } from "../../lib/i18n";

defineProps<{ title: string; message: string; confirmLabel: string }>();
const emit = defineEmits<{ confirm: []; cancel: [] }>();
</script>

<template>
    <Dialog @cancel="emit('cancel')">
        <SectionTitle>{{ title }}</SectionTitle>
        <p class="m-0">{{ message }}</p>
        <div class="mt-3.5 flex justify-end gap-2">
            <!-- Focus on Annuler: a reflex Enter must not confirm. showModal honours autofocus. -->
            <Button autofocus @click="emit('cancel')">{{ t("common.cancel") }}</Button>
            <Button variant="danger" @click="emit('confirm')">{{ confirmLabel }}</Button>
        </div>
    </Dialog>
</template>
