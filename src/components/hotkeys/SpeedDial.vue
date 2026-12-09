<script setup lang="ts">
import { Zap } from "@lucide/vue";
import { computed } from "vue";
import { dial, dtmf } from "../../lib/api";
import { t } from "../../lib/i18n";
import { store } from "../../lib/state";
import type { Hotkey } from "../../lib/types";
import Button from "../ui/Button.vue";
import HotkeyText from "./HotkeyText.vue";

// Dials its number or code. In a call (per inCall): transfers to it, sends it as DTMF, or is disabled.
const props = defineProps<{ hotkey: Hotkey; accountKey: string }>();

const enabled = computed(() => !store.call || (store.call.phase === "confirmed" && props.hotkey.inCall !== "none"));
const label = computed(() => t("hotkeys.speedDialItem", { target: props.hotkey.target, name: props.hotkey.name }));

function act() {
    const target = props.hotkey.target.trim();
    if (!store.call) store.run(dial(props.accountKey, target));
    else if (props.hotkey.inCall === "dtmf") store.run(dtmf(store.call.call, target));
    else store.transferTo(target);
}
</script>

<template>
    <Button size="tile" class="min-w-0" :disabled="!enabled" :aria-label="label" :title="label" @click="act">
        <Zap :size="14" class="flex-none text-muted" aria-hidden="true" />
        <HotkeyText :hotkey="hotkey" />
    </Button>
</template>
