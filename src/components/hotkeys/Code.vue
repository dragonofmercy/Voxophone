<script setup lang="ts">
import { Lightbulb, LightbulbOff } from "@lucide/vue";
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
    <Button size="tile" :class="['min-w-0', on && 'border-warn/50 bg-warn/15']" :disabled="!!store.call" :aria-label="label" :title="label" @click="store.run(dial(accountKey, hotkey.target.trim()))">
        <component :is="on ? Lightbulb : LightbulbOff" :size="14" class="flex-none" :class="on ? 'text-warn' : 'text-muted'" aria-hidden="true" />
        <HotkeyText :hotkey="hotkey" />
    </Button>
</template>
