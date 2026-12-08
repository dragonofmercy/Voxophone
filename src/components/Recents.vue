<script setup lang="ts">
import { PhoneIncoming, PhoneMissed, PhoneOutgoing } from "@lucide/vue";
import { computed } from "vue";
import { dial } from "../lib/api";
import { i18n, t } from "../lib/i18n";
import { store, who } from "../lib/state";
import type { HistoryEntry } from "../lib/types";
import SectionTitle from "./ui/SectionTitle.vue";

// History is oldest first.
const recent = computed(() => store.history.slice(-10).reverse());

function when(ms: number) {
  const d = new Date(ms);
  const today = d.toDateString() === new Date().toDateString();
  return today ? d.toLocaleTimeString(i18n.global.locale.value, { hour: "2-digit", minute: "2-digit" }) : d.toLocaleDateString(i18n.global.locale.value, { day: "2-digit", month: "2-digit" });
}

const kind = (e: HistoryEntry) => (!e.incoming ? t("recents.outgoing") : e.answered ? t("recents.incoming") : t("recents.missed"));
const missed = (e: HistoryEntry) => e.incoming && !e.answered;

// Call back from the account that handled it, when it still exists.
function callBack(e: HistoryEntry) {
  store.run(dial(store.app.accounts.some((a) => a.key === e.key) ? e.key : null, e.remote));
}
</script>

<template>
  <section>
    <SectionTitle>{{ t("recents.title") }}</SectionTitle>
    <ul v-if="recent.length" class="m-0 list-none p-0">
      <li v-for="(e, i) in recent" :key="i">
        <button
          type="button"
          class="flex w-full cursor-pointer items-center gap-2 border-0 border-b border-line bg-transparent px-1 py-1.5 text-left font-sans text-base font-medium hover:enabled:bg-accent/10 focus-visible:outline-1 focus-visible:outline-cyan disabled:cursor-default"
          :class="missed(e) ? 'text-danger' : 'text-text'"
          :disabled="!e.remote || !!store.call"
          :aria-label="t('recents.item', { kind: kind(e), name: who(e), when: when(e.atMs) })"
          @click="callBack(e)"
        >
          <span class="inline-flex w-3.5" :class="missed(e) ? 'text-danger' : 'text-muted'" aria-hidden="true">
            <PhoneOutgoing v-if="!e.incoming" :size="14" />
            <PhoneIncoming v-else-if="e.answered" :size="14" />
            <PhoneMissed v-else :size="14" />
          </span>
          <span class="min-w-0 flex-1 truncate">{{ who(e) }}</span>
          <span class="text-sm text-muted">{{ when(e.atMs) }}</span>
        </button>
      </li>
    </ul>
    <p v-else class="m-0 text-dim">{{ t("recents.empty") }}</p>
  </section>
</template>
