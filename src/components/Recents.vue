<script setup lang="ts">
import { Coffee, Copy, Phone, PhoneIncoming, PhoneMissed, PhoneOutgoing, Trash, UserPlus } from "@lucide/vue";
import { computed, ref } from "vue";
import { clearHistory, dial, removeHistory } from "../lib/api";
import { matchKey, numbers, visible } from "../lib/contacts";
import { i18n, t } from "../lib/i18n";
import { duration, store, who } from "../lib/state";
import type { HistoryEntry } from "../lib/types";
import { GUTTER, menuPoint, TD, TH } from "./list";
import ConfirmDialog from "./ui/ConfirmDialog.vue";
import ContextMenu, { type MenuItem } from "./ui/ContextMenu.vue";
import LinkButton from "./ui/LinkButton.vue";

// History is oldest first (at most 200 entries per account, store.rs); only the account picked in the account bar is shown.
const recent = computed(() => store.history.filter((e) => e.key === store.account?.key).reverse());

const COLS = ["w-8", "w-32", "", "w-28", "w-16"];
const confirming = ref(false);

function clear() {
    confirming.value = false;
    if (store.account) store.run(clearHistory(store.account.key));
}

const when = (ms: number) => new Date(ms).toLocaleString(i18n.global.locale.value, { weekday: "short", day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit", hourCycle: "h23" });
const kind = (e: HistoryEntry) => (!e.incoming ? t("recents.outgoing") : e.answered ? t("recents.incoming") : t("recents.missed"));
const missed = (e: HistoryEntry) => e.incoming && !e.answered;
const direction = (e: HistoryEntry) => (!e.incoming ? "out" : e.answered ? "in" : "missed");
const DIR_COLOR = { out: "text-accent-hi", in: "text-ok", missed: "text-danger" };
const callable = (e: HistoryEntry) => !!e.remote && !store.call;

// Call back from the account that handled it (the shown entries are the picked account's).
function callBack(e: HistoryEntry) {
    if (callable(e)) store.run(dial(e.key, e.remote));
}

// A click does nothing: actions are in the right-click menu (also the Menu key or Shift+F10 on a focused row).
const menu = ref<{ entry: HistoryEntry; x: number; y: number } | null>(null);

// Nothing to add for a caller without a number, or one already in the phonebook.
function addable(e: HistoryEntry) {
    const key = matchKey(e.remote);
    return !!key && !visible(e.key).some((c) => numbers(c).some((n) => matchKey(n) === key));
}
function addContact(e: HistoryEntry) {
    store.editContact({ lastName: e.name === e.remote ? "" : e.name, [e.remote.length <= 5 ? "internal" : "landline"]: e.remote });
}
function menuItems(e: HistoryEntry): MenuItem[] {
    return [
        { label: t("recents.call"), icon: Phone, disabled: !callable(e), action: () => callBack(e) },
        { label: t("recents.copyNumber"), icon: Copy, disabled: !e.remote, action: () => store.run(navigator.clipboard.writeText(e.remote)) },
        // Not while a contact is being typed: it would be replaced.
        { label: t("recents.addContact"), icon: UserPlus, disabled: !!store.contact || !addable(e), action: () => addContact(e) },
        { label: t("recents.remove"), icon: Trash, action: () => store.run(removeHistory(e.atMs, e.remote)) },
    ];
}
</script>

<template>
    <section class="flex min-h-0 flex-1 flex-col">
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
                            <th scope="col">{{ t("recents.duration") }}</th>
                        </tr>
                    </thead>
                    <tbody>
                        <tr
                            v-for="(e, i) in recent"
                            :key="i"
                            tabindex="0"
                            class="hover:bg-accent/10 focus-visible:bg-accent/10 focus-visible:outline-none"
                            :class="{ 'bg-accent/10': menu?.entry === e }"
                            :aria-label="t('recents.item', { kind: kind(e), name: who(e), when: when(e.atMs) })"
                            @contextmenu.prevent="menu = { entry: e, ...menuPoint($event) }"
                        >
                            <td :class="[TD, DIR_COLOR[direction(e)]]">
                                <span class="inline-flex align-middle" :title="kind(e)" aria-hidden="true">
                                    <PhoneOutgoing v-if="!e.incoming" :size="14" />
                                    <PhoneIncoming v-else-if="e.answered" :size="14" />
                                    <PhoneMissed v-else :size="14" />
                                </span>
                                <span class="sr-only">{{ kind(e) }}</span>
                            </td>
                            <td :class="[TD, 'text-muted tabular-nums']">{{ when(e.atMs) }}</td>
                            <td :class="[TD, 'truncate font-medium', missed(e) ? 'text-danger' : 'text-text']">{{ who(e) }}</td>
                            <td :class="[TD, 'selectable truncate text-muted tabular-nums']">{{ e.remote }}</td>
                            <td :class="[TD, 'text-right tabular-nums']">
                                <template v-if="e.answered">{{ duration(e.durationS) }}</template>
                                <span v-else-if="e.busy" class="inline-flex align-middle text-danger" :title="t('recents.busy')"
                                    ><PhoneMissed :size="14" aria-hidden="true" /><span class="sr-only">{{ t("recents.busy") }}</span></span
                                >
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
            <div class="flex h-7 flex-none items-center justify-between border-t px-2 text-2xs text-muted">
                <span>{{ t("recents.count", { count: recent.length }, recent.length) }}</span>
                <LinkButton v-if="recent.length" @click="confirming = true">{{ t("recents.clear") }}</LinkButton>
            </div>
        </div>
        <ContextMenu v-if="menu" :key="`${menu.entry.atMs}-${menu.x}-${menu.y}`" :items="menuItems(menu.entry)" :x="menu.x" :y="menu.y" :label="who(menu.entry)" @close="menu = null" />
        <ConfirmDialog v-if="confirming" :message="t('recents.clearConfirm')" :detail="t('recents.clearDetail')" :confirm-label="t('recents.clearAction')" @confirm="clear" @cancel="confirming = false" />
    </section>
</template>
