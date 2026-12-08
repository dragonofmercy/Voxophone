<script setup lang="ts">
import { Mail, Phone } from "@lucide/vue";
import { computed, ref } from "vue";
import { dial, voicemail } from "../lib/api";
import { t } from "../lib/i18n";
import { store } from "../lib/state";
import Keypad from "./Keypad.vue";
import KeypadToggle from "./KeypadToggle.vue";
import Badge from "./ui/Badge.vue";
import Button from "./ui/Button.vue";
import Card from "./ui/Card.vue";
import Input from "./ui/Input.vue";
import RoundButton from "./ui/RoundButton.vue";

const number = ref("");
const newMessages = computed(() => store.app.accounts.find((a) => a.isDefault)?.voicemailNew ?? 0);
const voicemailLabel = computed(() => t("dial.voicemailLabel", { count: newMessages.value }, newMessages.value));

function submit() {
  const n = number.value.trim();
  if (!n) return;
  store.error = null;
  dial(null, n).then(() => (number.value = ""), store.fail);
}
</script>

<template>
  <Card>
    <!-- h-25 = the keypad's height (4 keys of 22px + gaps): the strip keeps one height whatever is shown (CallPanel too). -->
    <form class="flex h-25 items-center gap-3.5" @submit.prevent="submit">
      <RoundButton type="submit" variant="ok" :disabled="!number.trim()" :aria-label="t('dial.call')" :title="t('dial.call')"><Phone :size="24" aria-hidden="true" /></RoundButton>
      <div class="flex min-w-0 flex-1 flex-col gap-1.5">
        <div class="flex gap-1.5">
          <Input v-model="number" class="min-w-0 flex-1" :placeholder="t('dial.placeholder')" :aria-label="t('dial.label')" autocomplete="off" />
          <KeypadToggle />
        </div>
        <!-- Icon-only, same size as the in-call action buttons. -->
        <Button variant="ghost" size="icon" class="relative self-start" :disabled="store.app.calls.length > 0" :aria-label="voicemailLabel" :title="voicemailLabel" @click="store.run(voicemail())">
          <Mail :size="16" aria-hidden="true" />
          <Badge :count="newMessages" />
        </Button>
      </div>
      <Keypad v-if="store.keypad" class="border-l border-line pl-3.5" @key="(k) => (number += k)" />
    </form>
  </Card>
</template>
