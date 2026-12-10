<script setup lang="ts">
import { CircleX, CircleCheck } from "@lucide/vue";
import { computed } from "vue";
import { dial } from "../../lib/api";
import { t } from "../../lib/i18n";
import { store } from "../../lib/state";
import type { Hotkey } from "../../lib/types";
import Button from "../ui/Button.vue";
import HotkeyText from "./HotkeyText.vue";

// Feature code (DND, day/night...): dials it, never during a call, and shows the state FreePBX publishes for it.
const props = defineProps<{ hotkey: Hotkey; accountKey: string }>();

// The code's hint is in use (busy, or ringing for some) while the feature is on.
const on = computed(() => ["busy", "ringing"].includes(store.blfState(props.accountKey, props.hotkey.target)));
const label = computed(() => t("hotkeys.item", { target: props.hotkey.target, name: props.hotkey.name, state: t(on.value ? "hotkeys.codeState.on" : "hotkeys.codeState.off") }));
</script>

<template>
    <!-- Background and border follow the state (merged over the Button variant by cn). -->
    <Button size="tile" :class="{ 'border-red-900 bg-red-950': on, 'border-green-900 bg-green-950': !on }" :disabled="!!store.call" :aria-label="label" :title="label" @click="store.run(dial(accountKey, hotkey.target))">
        <component :is="on ? CircleX : CircleCheck" :size="14" class="flex-none" :class="on ? 'text-red-500' : 'text-green-500'" aria-hidden="true" />
        <HotkeyText :hotkey="hotkey" />
    </Button>
</template>
