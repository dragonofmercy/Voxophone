<script setup lang="ts">
import { Phone, PhoneCall, PhoneOff, PhoneOutgoing } from "@lucide/vue";
import { computed } from "vue";
import { dial, pickup } from "../../lib/api";
import { t } from "../../lib/i18n";
import { store } from "../../lib/state";
import type { BlfState, Hotkey } from "../../lib/types";
import Button from "../ui/Button.vue";
import HotkeyText from "./HotkeyText.vue";

// Supervised extension. In a call: a transfer target; otherwise: picks up when it rings, calls when free.
const props = defineProps<{ hotkey: Hotkey; accountKey: string }>();

// Icon and colour together: the state stays readable without colour.
const ICON = { idle: Phone, ringing: PhoneCall, busy: PhoneOutgoing, unavailable: PhoneOff, unknown: PhoneOff };
const ICON_COLOR: Record<BlfState, string> = { idle: "text-text", ringing: "text-warn", busy: "text-danger", unavailable: "text-muted", unknown: "text-muted" };

const state = computed(() => store.blfState(props.accountKey, props.hotkey.target));
const enabled = computed(() => (store.call ? store.call.phase === "confirmed" : state.value === "ringing" || state.value === "idle"));
const label = computed(() => t("hotkeys.item", { target: props.hotkey.target, name: props.hotkey.name, state: t(`hotkeys.state.${state.value}`) }));

function act() {
    const target = props.hotkey.target.trim();
    if (store.call) store.transferTo(target);
    else if (state.value === "ringing") store.run(pickup(props.accountKey, target));
    else store.run(dial(props.accountKey, target));
}
</script>

<template>
    <Button size="tile" class="min-w-0" :class="{ 'animate-blink motion-reduce:animate-none motion-reduce:border-warn': state === 'ringing' }" :disabled="!enabled" :aria-label="label" :title="label" @click="act">
        <component :is="ICON[state]" :size="14" class="flex-none" :class="ICON_COLOR[state]" aria-hidden="true" />
        <HotkeyText :hotkey="hotkey" />
    </Button>
</template>
