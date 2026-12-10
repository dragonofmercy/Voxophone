<script setup lang="ts">
import { Coffee, PhoneIncoming, PhoneMissed, PhoneOutgoing } from "@lucide/vue";
import { computed, ref } from "vue";
import { clearHistory, dial } from "../lib/api";
import { i18n, t } from "../lib/i18n";
import { duration, store, who } from "../lib/state";
import type { HistoryEntry } from "../lib/types";
import ConfirmDialog from "./ui/ConfirmDialog.vue";
import LinkButton from "./ui/LinkButton.vue";
import SectionTitle from "./ui/SectionTitle.vue";

// History is oldest first (at most 200 entries, store.rs).
const recent = computed(() => store.history.slice().reverse());

const TH = "h-6 border-0 px-2 text-left text-2xs font-semibold text-muted";
// Header and rows are two tables (the header stays out of the scroll area): fixed layout, same column widths, same scrollbar gutter.
const COLS = ["w-8", "w-32", "", "w-28", "w-24", "w-16"];
const GUTTER = "[scrollbar-gutter:stable]";
const confirming = ref(false);

function clear() {
    confirming.value = false;
    store.run(clearHistory());
}
const TD = "h-6.5 border-0 border-b border-dr px-2 whitespace-nowrap";

const when = (ms: number) => new Date(ms).toLocaleString(i18n.global.locale.value, { weekday: "short", day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" });
const kind = (e: HistoryEntry) => (!e.incoming ? t("recents.outgoing") : e.answered ? t("recents.incoming") : t("recents.missed"));
const missed = (e: HistoryEntry) => e.incoming && !e.answered;
const direction = (e: HistoryEntry) => (!e.incoming ? "out" : e.answered ? "in" : "missed");
const DIR_COLOR = { out: "text-accent-hi", in: "text-ok", missed: "text-danger" };
const account = (e: HistoryEntry) => store.app.accounts.find((a) => a.key === e.key)?.label ?? "";
const callable = (e: HistoryEntry) => !!e.remote && !store.call;

// Call back from the account that handled it, when it still exists.
function callBack(e: HistoryEntry) {
    if (callable(e)) store.run(dial(store.app.accounts.some((a) => a.key === e.key) ? e.key : null, e.remote));
}
</script>

<template>
    <section class="flex min-h-32 flex-1 flex-col">
        <SectionTitle>{{ t("recents.title") }}</SectionTitle>
        <div class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-md border bg-card">
            <div :class="['flex-none overflow-y-hidden border-b', GUTTER]" aria-hidden="true">
                <table class="w-full table-fixed border-collapse text-sm">
                    <colgroup>
                        <col v-for="(c, i) in COLS" :key="i" :class="c" />
                    </colgroup>
                    <thead>
                        <tr>
                            <th :class="TH"></th>
                            <th :class="TH">{{ t("recents.date") }}</th>
                            <th :class="TH">{{ t("recents.name") }}</th>
                            <th :class="TH">{{ t("recents.number") }}</th>
                            <th :class="TH">{{ t("recents.account") }}</th>
                            <th :class="[TH, 'text-right']">{{ t("recents.duration") }}</th>
                        </tr>
                    </thead>
                </table>
            </div>
            <p v-if="!recent.length" class="m-0 flex flex-1 flex-col bg-background items-center justify-center gap-2 text-dim">
                <Coffee :size="24" aria-hidden="true" />
                {{ t("recents.empty") }}
            </p>
            <div v-else :class="['min-h-0 flex-1 overflow-y-auto bg-background', GUTTER]">
                <table class="w-full table-fixed border-collapse text-sm">
                    <colgroup>
                        <col v-for="(c, i) in COLS" :key="i" :class="c" />
                    </colgroup>
                    <!-- The visible header is the table above (hidden from screen readers); this one names the columns for them. -->
                    <thead class="sr-only">
                        <tr>
                            <th scope="col">{{ t("recents.direction") }}</th>
                            <th scope="col">{{ t("recents.date") }}</th>
                            <th scope="col">{{ t("recents.name") }}</th>
                            <th scope="col">{{ t("recents.number") }}</th>
                            <th scope="col">{{ t("recents.account") }}</th>
                            <th scope="col">{{ t("recents.duration") }}</th>
                        </tr>
                    </thead>
                    <tbody>
                        <!-- The whole row calls back on click; the name button gives keyboard access. -->
                        <tr v-for="(e, i) in recent" :key="i" :class="callable(e) ? 'cursor-pointer hover:bg-accent/10 focus-within:bg-accent/10' : ''" @click="callBack(e)">
                            <td :class="[TD, DIR_COLOR[direction(e)]]">
                                <span class="inline-flex align-middle" :title="kind(e)" aria-hidden="true">
                                    <PhoneOutgoing v-if="!e.incoming" :size="14" />
                                    <PhoneIncoming v-else-if="e.answered" :size="14" />
                                    <PhoneMissed v-else :size="14" />
                                </span>
                                <span class="sr-only">{{ kind(e) }}</span>
                            </td>
                            <td :class="[TD, 'text-muted tabular-nums']">{{ when(e.atMs) }}</td>
                            <td :class="TD">
                                <button
                                    type="button"
                                    class="block max-w-full cursor-pointer truncate border-0 bg-transparent p-0 text-left font-sans text-sm font-medium focus-visible:outline-1 focus-visible:outline-cyan disabled:cursor-default"
                                    :class="missed(e) ? 'text-danger' : 'text-text'"
                                    :disabled="!callable(e)"
                                    :aria-label="t('recents.item', { kind: kind(e), name: who(e), when: when(e.atMs) })"
                                    @click.stop="callBack(e)"
                                >
                                    {{ who(e) }}
                                </button>
                            </td>
                            <td :class="[TD, 'selectable truncate text-muted tabular-nums']">{{ e.remote }}</td>
                            <td :class="[TD, 'truncate text-dim']">{{ account(e) }}</td>
                            <td :class="[TD, 'text-right tabular-nums']">{{ e.answered ? duration(e.durationS) : "" }}</td>
                        </tr>
                    </tbody>
                </table>
            </div>
            <div class="flex h-7 flex-none items-center justify-between border-t px-2 text-2xs text-muted">
                <span>{{ t("recents.count", { count: recent.length }, recent.length) }}</span>
                <LinkButton v-if="recent.length" @click="confirming = true">{{ t("recents.clear") }}</LinkButton>
            </div>
        </div>
        <ConfirmDialog v-if="confirming" :message="t('recents.clearConfirm')" :detail="t('recents.clearDetail')" :confirm-label="t('recents.clearAction')" @confirm="clear" @cancel="confirming = false" />
    </section>
</template>
