<script setup lang="ts">
import { ArrowRightLeft, MicOff, Pause, Phone, PhoneOff } from "@lucide/vue";
import { computed, onMounted, onUnmounted, ref } from "vue";
import { answer, dtmf, hangup, hold, keyTone, mute } from "../lib/api";
import { t } from "../lib/i18n";
import { duration, store, who } from "../lib/state";
import type { CallView } from "../lib/types";
import Keypad from "./Keypad.vue";
import KeypadToggle from "./KeypadToggle.vue";
import Button from "./ui/Button.vue";
import Card from "./ui/Card.vue";
import ErrorMessage from "./ui/ErrorMessage.vue";
import Vr from "./ui/Vr.vue";

/** `ended`: the call is over (busy or declined), shown with that reason as its status and no live action. */
const { call, ended } = defineProps<{ call: CallView; ended?: string }>();

const now = ref(Date.now());

let timer: ReturnType<typeof setInterval>;
onMounted(() => (timer = setInterval(() => (now.value = Date.now()), 1000)));
onUnmounted(() => clearInterval(timer));

const ringingIn = computed(() => store.ringing?.call === call.call);
const up = computed(() => call.phase === "confirmed");
// The receiving account only matters when there are several.
const account = computed(() => (store.app.accounts.length > 1 ? store.app.accounts.find((a) => a.key === call.key)?.label : undefined));
const time = computed(() => (call.sinceMs === null ? "" : duration((now.value - call.sinceMs) / 1000)));

const status = computed(() => {
    if (ended) return ended;
    if (ringingIn.value) return t("call.incoming");
    if (call.phase === "calling") return t("call.calling");
    if (call.phase === "ringing" || call.phase === "early") return t("call.ringing");
    if (call.phase === "connecting") return t("call.connecting");
    return call.held ? t("call.held") : t("call.connected");
});
const dot = computed(() => (ended ? "bg-danger" : !up.value ? "bg-grey" : call.held ? "bg-warn" : "bg-ok"));
</script>

<template>
    <Card as="section" :aria-label="t('call.panel')">
        <!-- Same fixed height as DialPad: the strip does not move between call states or with the keypad hidden. -->
        <div class="flex h-25 items-center gap-3.5">
            <!-- Full height, action row at the bottom: the buttons sit at the same place as DialPad's in every state. -->
            <div class="flex min-w-0 flex-1 flex-col justify-between gap-1.5 self-stretch">
                <div class="flex items-baseline gap-2">
                    <span class="selectable min-w-0 truncate text-lg font-semibold">{{ who(call) }}</span>
                    <span v-if="call.name && call.remote && call.name !== call.remote" class="selectable text-muted">{{ call.remote }}</span>
                    <span v-if="time" class="ml-auto font-medium tabular-nums">{{ time }}</span>
                </div>
                <div class="flex items-center gap-1.5 text-sm" :class="ended ? 'text-danger' : 'text-muted'" :role="ended ? 'status' : undefined">
                    <span class="size-1.5 flex-none rounded-full" :class="dot" aria-hidden="true"></span>
                    <span>{{ status }}</span>
                    <span v-if="account" class="text-dim">- {{ t("call.via", { account }) }}</span>
                </div>
                <div class="flex gap-1.5">
                    <!-- Text buttons: an icon-only answer and decline pair was too easy to mix up. -->
                    <template v-if="ringingIn">
                        <Button size="compact" @click="store.run(answer(call.call))"><Phone :size="16" aria-hidden="true" />{{ t("call.answer") }}</Button>
                        <Button variant="danger" size="compact" @click="store.run(hangup(call.call))"><PhoneOff :size="16" aria-hidden="true" />{{ t("call.decline") }}</Button>
                    </template>
                    <template v-else>
                        <Button variant="danger" size="compact" :disabled="!!ended" @click="store.run(hangup(call.call))"><PhoneOff :size="16" aria-hidden="true" />{{ t("call.hangup") }}</Button>
                        <!-- Hold and mute reflect the backend state only, never toggled locally. -->
                        <Button :variant="call.held ? 'on' : 'default'" size="icon" :aria-pressed="call.held" :aria-label="t('call.hold')" :title="t('call.hold')" :disabled="!up" @click="store.run(hold(call.call, !call.held))"
                            ><Pause :size="16" aria-hidden="true"
                        /></Button>
                        <Button :variant="call.muted ? 'on' : 'default'" size="icon" :aria-pressed="call.muted" :aria-label="t('call.mute')" :title="t('call.mute')" :disabled="!up" @click="store.run(mute(call.call, !call.muted))"
                            ><MicOff :size="16" aria-hidden="true"
                        /></Button>
                        <Button :variant="store.transfer ? 'on' : 'default'" size="icon" :aria-pressed="!!store.transfer" :aria-label="t('call.transfer')" :title="t('call.transfer')" :disabled="!up" @click="store.transfer || store.transferTo('')"
                            ><ArrowRightLeft :size="16" aria-hidden="true"
                        /></Button>
                        <Vr />
                        <KeypadToggle :disabled="!up" />
                    </template>
                </div>
            </div>

            <Keypad v-if="store.keypad && up" class="border-l pl-3.5" @key="(k) => (store.run(dtmf(call.call, k)), store.run(keyTone(k)))" />
        </div>

        <ErrorMessage v-if="call.error" class="selectable mt-2">{{ call.error }}</ErrorMessage>
    </Card>
</template>
