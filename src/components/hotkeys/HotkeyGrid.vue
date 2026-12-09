<script setup lang="ts">
import { computed } from "vue";
import { t } from "../../lib/i18n";
import { store } from "../../lib/state";
import type { Hotkey } from "../../lib/types";
import KeyBlf from "./KeyBlf.vue";
import KeyCode from "./KeyCode.vue";
import KeySeparator from "./KeySeparator.vue";
import KeySpeedDial from "./KeySpeedDial.vue";

// One component per kind: each owns its look, state and action.
const BY_KIND = { blf: KeyBlf, speedDial: KeySpeedDial, code: KeyCode, separator: KeySeparator };

// The grid of the account picked in the account bar (the default one), each hotkey at its own cell; gaps stay empty.
const account = computed(() => store.config.accounts.find((a) => a.isDefault) ?? store.config.accounts[0]);
const cells = computed(() => {
    const hotkeys = account.value?.hotkeys ?? [];
    if (!hotkeys.length) return [];
    const count = (Math.floor(Math.max(...hotkeys.map((e) => e.position)) / 4) + 1) * 4;
    const out: (Hotkey | undefined)[] = Array(count).fill(undefined);
    for (const e of hotkeys) out[e.position] = e;
    return out;
});
</script>

<template>
    <section v-if="account && cells.length" :aria-label="t('hotkeys.title')">
        <div class="grid grid-cols-4 gap-1">
            <template v-for="(e, i) in cells" :key="i">
                <component :is="BY_KIND[e.kind]" v-if="e" :hotkey="e" :account-key="account.key" />
                <div v-else aria-hidden="true" class="h-8 rounded-md border border-dashed border-dr"></div>
            </template>
        </div>
    </section>
</template>
