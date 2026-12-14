<script setup lang="ts">
import { nextTick, onMounted, ref, useTemplateRef } from "vue";
import { saveContact } from "../lib/api";
import { t } from "../lib/i18n";
import { store } from "../lib/state";
import type { Contact } from "../lib/types";
import Alert from "./ui/Alert.vue";
import Button from "./ui/Button.vue";
import Card from "./ui/Card.vue";
import FieldLabel from "./ui/FieldLabel.vue";
import Input from "./ui/Input.vue";

// Inline, never a Dialog: a modal would block answering a call. Edits stay in a copy until saved.
const c = ref<Contact>({ ...store.contact! });
const error = ref("");
let saving = false;
const first = useTemplateRef("first");
const alert = useTemplateRef("alert");

onMounted(() => nextTick(() => first.value?.$el.focus()));

const close = () => (store.contact = null);

function submit() {
    // Enter pressed twice would add the contact twice.
    if (saving) return;
    saving = true;
    error.value = "";
    const sent = store.contact;
    saveContact({ ...c.value })
        .then(
            (list) => {
                store.contacts = list;
                if (store.contact === sent) close();
            },
            (e) => {
                // The form was closed meanwhile, maybe opened again on another contact: the error is not about what it shows.
                if (store.contact !== sent) return store.fail(e);
                error.value = String(e);
                nextTick(() => alert.value?.$el.scrollIntoView({ block: "nearest" }));
            },
        )
        .finally(() => (saving = false));
}
</script>

<template>
    <Card class="min-h-0 flex-1 overflow-y-auto p-3">
        <form class="flex flex-col gap-3" novalidate :aria-label="c.id ? t('contacts.editTitle') : t('contacts.newTitle')" @submit.prevent="submit" @keydown.esc="close">
            <div class="grid grid-cols-3 gap-3">
                <label>
                    <FieldLabel>{{ t("contacts.firstName") }}</FieldLabel>
                    <Input ref="first" v-model="c.firstName" class="w-full" autocomplete="off" />
                </label>
                <label>
                    <FieldLabel>{{ t("contacts.lastName") }}</FieldLabel>
                    <Input v-model="c.lastName" class="w-full" autocomplete="off" />
                </label>
                <label>
                    <FieldLabel>{{ t("contacts.company") }}</FieldLabel>
                    <Input v-model="c.company" class="w-full" autocomplete="off" />
                </label>
            </div>
            <div class="grid grid-cols-3 gap-3">
                <label v-for="field in ['internal', 'landline', 'mobile'] as const" :key="field">
                    <FieldLabel>{{ t(`contacts.${field}`) }}</FieldLabel>
                    <Input v-model="c[field]" class="w-full" inputmode="tel" autocomplete="off" />
                </label>
            </div>
            <Alert v-if="error" ref="alert" variant="error">{{ error }}</Alert>
            <div class="flex justify-between gap-2">
                <Button @click="close">{{ t("common.cancel") }}</Button>
                <Button type="submit" variant="primary">{{ t("common.save") }}</Button>
            </div>
        </form>
    </Card>
</template>
