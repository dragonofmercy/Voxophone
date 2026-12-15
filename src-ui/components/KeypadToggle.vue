<script setup lang="ts">
import { Keyboard } from "@lucide/vue";
import { computed } from "vue";
import { t } from "../lib/i18n";
import { store } from "../lib/state";
import Button from "./ui/Button.vue";

const label = computed(() => t(store.keypad ? "main.hideKeypad" : "main.showKeypad"));
</script>

<template>
    <Button :variant="store.keypad ? 'on' : 'default'" size="icon" :aria-pressed="store.keypad" :aria-label="label" :title="label" @click="store.toggleKeypad()"><Keyboard :size="16" aria-hidden="true" /></Button>
</template>
