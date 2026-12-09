<script setup lang="ts">
import { Lightbulb, LightbulbOff, Phone, PhoneCall, PhoneOff, PhoneOutgoing, Zap } from "@lucide/vue";
import { computed } from "vue";
import { dial, dtmf, pickup } from "../lib/api";
import { t } from "../lib/i18n";
import { store } from "../lib/state";
import type { Hotkey, BlfState } from "../lib/types";
import Button from "./ui/Button.vue";
import SectionTitle from "./ui/SectionTitle.vue";

// Icon and colour together: the state stays readable without colour.
const ICON = { idle: Phone, ringing: PhoneCall, busy: PhoneOutgoing, unavailable: PhoneOff, unknown: PhoneOff };
const ICON_COLOR: Record<BlfState, string> = { idle: "text-text", ringing: "text-warn", busy: "text-danger", unavailable: "text-muted", unknown: "text-muted" };
const stateText = (s: BlfState) => t(`hotkeys.state.${s}`);

// The grid of the account picked in the account bar (the default one), each entry at its own cell; gaps stay empty.
const account = computed(() => store.config.accounts.find((a) => a.isDefault) ?? store.config.accounts[0]);
const cells = computed(() => {
    const hotkeys = account.value?.hotkeys ?? [];
    if (!hotkeys.length) return [];
    const count = (Math.floor(Math.max(...hotkeys.map((e) => e.position)) / 4) + 1) * 4;
    const out: (Hotkey | undefined)[] = Array(count).fill(undefined);
    for (const e of hotkeys) out[e.position] = e;
    return out;
});
const state = (e: Hotkey) => store.app.blf.find((b) => b.key === account.value!.key && b.extension === e.target.trim())?.state ?? "unknown";
// A feature code's hint is in use (busy, or ringing for some) while the feature is on.
const codeOn = (e: Hotkey) => state(e) === "busy" || state(e) === "ringing";

// blf, in a call: any extension is a transfer target; otherwise: pick up a ringing one, call a free one.
// speedDial: dials, or in a call transfers to its target, sends it as DTMF or is disabled. code: dials, never during a call.
const inCall = computed(() => store.call?.phase === "confirmed");
function enabled(e: Hotkey) {
    if (e.kind === "blf") return store.call ? inCall.value : state(e) === "ringing" || state(e) === "idle";
    if (e.kind === "speedDial") return !store.call || (inCall.value && e.inCall !== "none");
    return !store.call;
}

function act(e: Hotkey) {
    const target = e.target.trim();
    const key = account.value!.key;
    if (e.kind === "speedDial" && store.call) {
        if (e.inCall === "dtmf") store.run(dtmf(store.call.call, target));
        else store.transferTo(target);
    } else if (e.kind === "blf" && store.call) store.transferTo(target);
    else if (e.kind === "blf" && state(e) === "ringing") store.run(pickup(key, target));
    else store.run(dial(key, target));
}

function label(e: Hotkey) {
    if (e.kind === "speedDial") return t("hotkeys.speedDialItem", { target: e.target, name: e.name });
    const s = e.kind === "code" ? t(codeOn(e) ? "hotkeys.codeState.on" : "hotkeys.codeState.off") : stateText(state(e));
    return t("hotkeys.item", { target: e.target, name: e.name, state: s });
}
</script>

<template>
    <section v-if="cells.length" :aria-label="t('hotkeys.title')">
        <div class="grid grid-cols-4 gap-1">
            <template v-for="(e, i) in cells" :key="i">
                <SectionTitle v-if="e?.kind === 'separator'" class="m-0 flex h-8 items-end truncate px-1 pb-1">{{ e.name }}</SectionTitle>
                <Button
                    v-else-if="e"
                    size="tile"
                    class="min-w-0"
                    :class="{ 'animate-blink motion-reduce:animate-none motion-reduce:border-warn': e.kind === 'blf' && state(e) === 'ringing' }"
                    :disabled="!enabled(e)"
                    :aria-label="label(e)"
                    :title="label(e)"
                    @click="act(e)"
                >
                    <span v-if="e.kind === 'blf'" class="inline-flex flex-none" :class="ICON_COLOR[state(e)]"><component :is="ICON[state(e)]" :size="14" aria-hidden="true" /></span>
                    <span v-else-if="e.kind === 'code'" class="inline-flex flex-none" :class="codeOn(e) ? 'text-warn' : 'text-muted'"><component :is="codeOn(e) ? Lightbulb : LightbulbOff" :size="14" aria-hidden="true" /></span>
                    <Zap v-else :size="14" class="flex-none text-muted" aria-hidden="true" />
                    <span v-if="e.showTarget || !e.name">{{ e.target }}</span>
                    <span v-if="e.name" class="min-w-0 truncate" :class="{ 'text-muted': e.showTarget }">{{ e.name }}</span>
                </Button>
                <div v-else aria-hidden="true" class="h-8 border border-dashed border-dr rounded-md"></div>
            </template>
        </div>
    </section>
</template>
