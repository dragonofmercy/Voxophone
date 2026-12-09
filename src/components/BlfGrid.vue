<script setup lang="ts">
import { Phone, PhoneCall, PhoneOff, PhoneOutgoing } from "@lucide/vue";
import { computed } from "vue";
import { dial, pickup } from "../lib/api";
import { t } from "../lib/i18n";
import { store } from "../lib/state";
import type { BlfEntry, BlfState } from "../lib/types";
import Button from "./ui/Button.vue";
import SectionTitle from "./ui/SectionTitle.vue";

// Icon and colour together: the state stays readable without colour.
const ICON = { idle: Phone, ringing: PhoneCall, busy: PhoneOutgoing, unavailable: PhoneOff, unknown: PhoneOff };
const ICON_COLOR: Record<BlfState, string> = { idle: "text-text", ringing: "text-warn", busy: "text-danger", unavailable: "text-muted", unknown: "text-muted" };
const stateText = (s: BlfState) => t(`blf.state.${s}`);

// The grid of the account picked in the account bar (the default one), each entry at its own cell; gaps stay empty.
const account = computed(() => store.config.accounts.find((a) => a.isDefault) ?? store.config.accounts[0]);
const cells = computed(() => {
    const blf = account.value?.blf ?? [];
    if (!blf.length) return [];
    const count = (Math.floor(Math.max(...blf.map((e) => e.position)) / 4) + 1) * 4;
    const out: (BlfEntry | undefined)[] = Array(count).fill(undefined);
    for (const e of blf) out[e.position] = e;
    return out;
});
const state = (e: BlfEntry) => store.app.blf.find((b) => b.key === account.value!.key && b.extension === e.extension.trim())?.state ?? "unknown";

// In a call: any extension is a transfer target. Otherwise: pick up a ringing one, call a free one.
const inCall = computed(() => store.call?.phase === "confirmed");
const enabled = (s: BlfState) => (store.call ? inCall.value : s === "ringing" || s === "idle");

function act(e: BlfEntry) {
    const ext = e.extension.trim();
    if (store.call) store.transferTo(ext);
    else if (state(e) === "ringing") store.run(pickup(account.value!.key, ext));
    else store.run(dial(account.value!.key, ext));
}
</script>

<template>
    <section v-if="cells.length">
        <SectionTitle>{{ t("blf.title") }}</SectionTitle>
        <div class="grid grid-cols-4 gap-1">
            <template v-for="(e, i) in cells" :key="i">
                <Button
                    v-if="e"
                    size="tile"
                    class="min-w-0"
                    :class="{ 'animate-blink motion-reduce:animate-none motion-reduce:border-warn': state(e) === 'ringing' }"
                    :disabled="!enabled(state(e))"
                    :aria-label="t('blf.item', { extension: e.extension, name: e.name, state: stateText(state(e)) })"
                    :title="stateText(state(e))"
                    @click="act(e)"
                >
                    <span class="inline-flex flex-none" :class="ICON_COLOR[state(e)]"><component :is="ICON[state(e)]" :size="14" aria-hidden="true" /></span>
                    <span>{{ e.extension }}</span>
                    <span v-if="e.name" class="min-w-0 truncate text-muted">{{ e.name }}</span>
                </Button>
                <div v-else aria-hidden="true"></div>
            </template>
        </div>
    </section>
</template>
