<script setup lang="ts">
import { PhoneIncoming, PhoneMissed, PhoneOutgoing } from "@lucide/vue";
import { computed } from "vue";
import { dial } from "../lib/api";
import { i18n, t } from "../lib/i18n";
import { duration, store, who } from "../lib/state";
import type { HistoryEntry } from "../lib/types";
import SectionTitle from "./ui/SectionTitle.vue";

// History is oldest first (at most 200 entries, store.rs).
const recent = computed(() => store.history.slice().reverse());

const TH = "sticky top-0 h-6 border-0 border-b border-line2 bg-field px-2 text-left text-2xs font-semibold text-muted";
const TD = "h-6.5 border-0 border-b border-line px-2 whitespace-nowrap";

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
    <div v-if="recent.length" class="min-h-0 flex-1 overflow-auto rounded-lg border border-line bg-field">
      <table class="w-full border-collapse text-sm">
        <thead>
          <tr>
            <th scope="col" :class="[TH, 'w-8 min-w-8']">
              <span class="sr-only">{{ t("recents.direction") }}</span>
            </th>
            <th scope="col" :class="TH">{{ t("recents.date") }}</th>
            <th scope="col" :class="TH">{{ t("recents.name") }}</th>
            <th scope="col" :class="TH">{{ t("recents.number") }}</th>
            <th scope="col" :class="TH">{{ t("recents.account") }}</th>
            <th scope="col" :class="[TH, 'text-right']">{{ t("recents.duration") }}</th>
          </tr>
        </thead>
        <tbody>
          <!-- The whole row calls back on click; the name button gives keyboard access. -->
          <tr v-for="(e, i) in recent" :key="i" :class="callable(e) ? 'cursor-pointer hover:bg-accent/10 focus-within:bg-accent/10' : ''" @click="callBack(e)">
            <!-- Fixed width: the name column takes all the rest (w-full) and squeezed this one to nothing. -->
            <td :class="[TD, 'w-8 min-w-8', DIR_COLOR[direction(e)]]">
              <span class="inline-flex align-middle" :title="kind(e)" aria-hidden="true">
                <PhoneOutgoing v-if="!e.incoming" :size="14" />
                <PhoneIncoming v-else-if="e.answered" :size="14" />
                <PhoneMissed v-else :size="14" />
              </span>
              <span class="sr-only">{{ kind(e) }}</span>
            </td>
            <td :class="[TD, 'text-muted tabular-nums']">{{ when(e.atMs) }}</td>
            <td :class="[TD, 'w-full max-w-0']">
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
            <td :class="[TD, 'selectable text-muted tabular-nums']">{{ e.remote }}</td>
            <td :class="[TD, 'text-dim']">{{ account(e) }}</td>
            <td :class="[TD, 'text-right tabular-nums']">{{ e.answered ? duration(e.durationS) : "" }}</td>
          </tr>
        </tbody>
      </table>
    </div>
    <p v-else class="m-0 text-dim">{{ t("recents.empty") }}</p>
  </section>
</template>
