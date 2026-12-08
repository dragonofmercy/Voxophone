<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { answer, dtmf, hangup, hold, mute } from "../lib/api";
import { t } from "../lib/i18n";
import { store, who } from "../lib/state";
import type { CallView } from "../lib/types";
import Keypad from "./Keypad.vue";
import Button from "./ui/Button.vue";
import Card from "./ui/Card.vue";
import ErrorMessage from "./ui/ErrorMessage.vue";

const { call } = defineProps<{ call: CallView }>();

const now = ref(Date.now());
const pad = ref(false);

let timer: ReturnType<typeof setInterval>;
onMounted(() => (timer = setInterval(() => (now.value = Date.now()), 1000)));
onUnmounted(() => clearInterval(timer));

const ringingIn = computed(() => store.ringing?.call === call.call);
const up = computed(() => call.phase === "confirmed");
// The receiving account only matters when there are several.
const account = computed(() => (store.app.accounts.length > 1 ? store.app.accounts.find((a) => a.key === call.key)?.label : undefined));

function duration(ms: number) {
  const s = Math.max(0, Math.floor(ms / 1000));
  const p = (n: number) => String(n).padStart(2, "0");
  const h = Math.floor(s / 3600);
  return (h ? `${h}:` : "") + `${p(Math.floor(s / 60) % 60)}:${p(s % 60)}`;
}

const status = computed(() => {
  if (ringingIn.value) return t("call.incoming");
  if (call.phase === "calling") return t("call.calling");
  if (call.phase === "ringing" || call.phase === "early") return t("call.ringing");
  if (call.phase === "connecting") return t("call.connecting");
  const time = call.sinceMs === null ? "" : duration(now.value - call.sinceMs);
  return call.held ? t("call.held", { time }) : time;
});
</script>

<template>
  <Card as="section" :aria-label="t('call.panel')">
    <div class="selectable truncate text-lg font-semibold">{{ who(call) }}</div>
    <div v-if="call.name && call.remote && call.name !== call.remote" class="selectable mt-0.5 min-h-3.75 text-sm text-muted">{{ call.remote }}</div>
    <div class="mt-0.5 min-h-3.75 text-sm text-muted">{{ status }}{{ account ? ` - ${account}` : "" }}</div>

    <div v-if="ringingIn" class="mt-3 grid grid-cols-2 gap-1.5">
      <Button variant="ok" class="justify-center" @click="store.run(answer(call.call))">{{ t("call.answer") }}</Button>
      <Button variant="danger" class="justify-center" @click="store.run(hangup(call.call))">{{ t("call.decline") }}</Button>
    </div>
    <template v-else>
      <div class="mt-3 grid grid-cols-2 gap-1.5">
        <!-- Hold and mute reflect the backend state only, never toggled locally. -->
        <Button :variant="call.held ? 'on' : 'ghost'" class="justify-center" :aria-pressed="call.held" :disabled="!up" @click="store.run(hold(call.call, !call.held))">{{ t("call.hold") }}</Button>
        <Button :variant="call.muted ? 'on' : 'ghost'" class="justify-center" :aria-pressed="call.muted" :disabled="!up" @click="store.run(mute(call.call, !call.muted))">{{ t("call.mute") }}</Button>
        <Button :variant="pad ? 'on' : 'ghost'" class="justify-center" :aria-pressed="pad" :disabled="!up" @click="pad = !pad">{{ t("common.keypad") }}</Button>
        <Button :variant="store.transfer ? 'on' : 'ghost'" class="justify-center" :aria-pressed="!!store.transfer" :disabled="!up" @click="store.transfer || store.transferTo('')">{{ t("call.transfer") }}</Button>
      </div>
      <Keypad v-if="pad && up" @key="(k) => store.run(dtmf(call.call, k))" />
      <Button variant="danger" class="mt-2 w-full justify-center" @click="store.run(hangup(call.call))">{{ t("call.hangup") }}</Button>
    </template>

    <ErrorMessage v-if="call.error" class="selectable mt-2">{{ call.error }}</ErrorMessage>
  </Card>
</template>
