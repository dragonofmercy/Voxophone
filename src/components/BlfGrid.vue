<script setup lang="ts">
import { Phone, PhoneCall, PhoneOff, PhoneOutgoing } from "@lucide/vue";
import { computed } from "vue";
import { dial, pickup } from "../lib/api";
import { t } from "../lib/i18n";
import { store } from "../lib/state";
import type { BlfState, BlfView } from "../lib/types";
import Button from "./ui/Button.vue";
import SectionTitle from "./ui/SectionTitle.vue";

// Icon and colour together: the state stays readable without colour.
const ICON = { idle: Phone, ringing: PhoneCall, busy: PhoneOutgoing, unavailable: PhoneOff, unknown: PhoneOff };
const ICON_COLOR: Record<BlfState, string> = { idle: "text-text", ringing: "text-warn", busy: "text-danger", unavailable: "text-muted", unknown: "text-muted" };
const stateText = (s: BlfState) => t(`blf.state.${s}`);

// In a call: any extension is a transfer target. Otherwise: pick up a ringing one, call a free one.
const inCall = computed(() => store.call?.phase === "confirmed");
const enabled = (b: BlfView) => (store.call ? inCall.value : b.state === "ringing" || b.state === "idle");
const name = (b: BlfView) => store.blfName(b.key, b.extension);

function act(b: BlfView) {
    if (store.call) store.transferTo(b.extension);
    else if (b.state === "ringing") store.run(pickup(b.key, b.extension));
    else store.run(dial(b.key, b.extension));
}
</script>

<template>
    <section>
        <SectionTitle>{{ t("blf.title") }}</SectionTitle>
        <div class="grid grid-cols-[repeat(auto-fill,minmax(170px,1fr))] gap-1">
            <Button
                v-for="(b, i) in store.app.blf"
                :key="i"
                size="tile"
                class="min-w-0"
                :class="{ 'animate-blink motion-reduce:animate-none motion-reduce:border-warn': b.state === 'ringing' }"
                :disabled="!enabled(b)"
                :aria-label="t('blf.item', { extension: b.extension, name: name(b), state: stateText(b.state) })"
                :title="stateText(b.state)"
                @click="act(b)"
            >
                <span class="inline-flex flex-none" :class="ICON_COLOR[b.state]"><component :is="ICON[b.state]" :size="14" aria-hidden="true" /></span>
                <span>{{ b.extension }}</span>
                <span v-if="name(b)" class="min-w-0 truncate text-muted">{{ name(b) }}</span>
            </Button>
        </div>
    </section>
</template>
