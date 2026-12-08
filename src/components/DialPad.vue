<script setup lang="ts">
import { Grid3x3 } from "@lucide/vue";
import { ref } from "vue";
import { dial } from "../lib/api";
import { t } from "../lib/i18n";
import { store } from "../lib/state";
import Keypad from "./Keypad.vue";
import Button from "./ui/Button.vue";
import Input from "./ui/Input.vue";

const number = ref("");
const pad = ref(false);

function submit() {
  const n = number.value.trim();
  if (!n) return;
  store.error = null;
  dial(null, n).then(() => (number.value = ""), store.fail);
}
</script>

<template>
  <form @submit.prevent="submit">
    <div class="flex gap-1.5">
      <Input v-model="number" class="min-w-0 flex-1" :placeholder="t('dial.placeholder')" :aria-label="t('dial.label')" autocomplete="off" />
      <Button variant="ghost" size="compact" :aria-label="t('common.keypad')" :aria-pressed="pad" :title="t('common.keypad')" @click="pad = !pad"><Grid3x3 :size="16" aria-hidden="true" /></Button>
      <Button type="submit" variant="ok" size="compact" :disabled="!number.trim()">{{ t("dial.call") }}</Button>
    </div>
    <Keypad v-if="pad" @key="(k) => (number += k)" />
  </form>
</template>
