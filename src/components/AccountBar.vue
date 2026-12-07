<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, useTemplateRef } from "vue";
import { setDefaultAccount } from "../lib/api";
import { store } from "../lib/state";
import type { RegView } from "../lib/types";
import StatusDot from "./ui/StatusDot.vue";

const REG_TEXT: Record<RegView["kind"], string> = { off: "Non enregistré", registering: "Enregistrement en cours", ok: "Enregistré", failed: "Échec d'enregistrement" };
const REG_TONE = { off: "grey", registering: "warn", ok: "ok", failed: "danger" } as const;

// The number in grey after the name, unless the label already is the number.
const number = (a: { key: string; label: string }) => {
  const ext = store.config.accounts.find((c) => c.key === a.key)?.extension;
  return ext && ext !== a.label ? ext : "";
};

const open = ref(false);
const root = useTemplateRef("root");

const accounts = computed(() => store.app.accounts);
const current = computed(() => accounts.value.find((a) => a.isDefault) ?? accounts.value[0]);
const RANK: Record<RegView["kind"], number> = { ok: 0, registering: 1, off: 2, failed: 3 };
// The closed bar shows the worst registration of all accounts: a failing non-default account must not go unnoticed.
const worst = computed(() => accounts.value.reduce<RegView>((w, a) => (RANK[a.reg.kind] > RANK[w.kind] ? a.reg : w), { kind: "ok" }));

// Picking the current default does nothing: there is always exactly one default.
function pick(key: string) {
  open.value = false;
  if (key !== current.value?.key) store.run(setDefaultAccount(key));
}

const click = (e: MouseEvent) => open.value && !root.value?.contains(e.target as Node) && (open.value = false);
const key = (e: KeyboardEvent) => e.key === "Escape" && (open.value = false);
onMounted(() => {
  window.addEventListener("click", click);
  window.addEventListener("keydown", key);
});
onUnmounted(() => {
  window.removeEventListener("click", click);
  window.removeEventListener("keydown", key);
});
</script>

<template>
  <div v-if="current" ref="root" class="relative">
    <template v-if="accounts.length > 1">
      <button
        type="button"
        class="flex h-8.5 w-full cursor-pointer items-center gap-2 rounded-md border border-line bg-field px-2.5 text-left font-sans text-base font-medium text-text focus-visible:border-cyan focus-visible:outline-none focus-visible:ring-3 focus-visible:ring-cyan/15"
        aria-label="Compte par défaut"
        aria-haspopup="listbox"
        :aria-expanded="open"
        @click="open = !open"
      >
        <StatusDot :tone="REG_TONE[worst.kind]" :label="REG_TEXT[worst.kind]" />
        <span class="min-w-0 flex-1 truncate"
          >{{ current.label }}<span v-if="number(current)" class="ml-1.5 font-normal text-muted">{{ number(current) }}</span></span
        >
        <span class="text-sm text-muted">{{ accounts.length }} comptes</span>
      </button>
      <div v-if="open" class="absolute top-9.5 right-0 left-0 z-20 rounded-lg border border-line2 bg-panel p-1.25 shadow-[0_14px_34px_rgba(0,0,0,0.55)]" role="listbox" aria-label="Compte par défaut">
        <button
          v-for="a in accounts"
          :key="a.key"
          type="button"
          role="option"
          :aria-selected="a.key === current.key"
          class="flex h-8 w-full cursor-pointer items-center gap-2 rounded-sm border-0 px-2.5 text-left font-sans text-base font-medium"
          :class="a.key === current.key ? 'bg-accent/24 text-white' : 'bg-transparent text-text hover:bg-accent/16'"
          @click="pick(a.key)"
        >
          <StatusDot :tone="REG_TONE[a.reg.kind]" :label="REG_TEXT[a.reg.kind]" /><span class="min-w-0 flex-1 truncate"
            >{{ a.label }}<span v-if="number(a)" class="ml-1.5 font-normal text-muted">{{ number(a) }}</span></span
          >
        </button>
      </div>
    </template>
    <div v-else class="flex h-8.5 w-full items-center gap-2 rounded-md border border-line bg-field px-2.5 text-left font-sans text-base font-medium text-text">
      <StatusDot :tone="REG_TONE[worst.kind]" :label="REG_TEXT[worst.kind]" /><span class="min-w-0 flex-1 truncate"
        >{{ current.label }}<span v-if="number(current)" class="ml-1.5 font-normal text-muted">{{ number(current) }}</span></span
      >
    </div>
    <template v-for="a in accounts" :key="a.key">
      <p v-if="a.reg.kind === 'failed'" class="selectable mt-1 mb-0 text-sm text-danger">{{ a.key === current.key ? a.reg.reason : `Compte ${a.label} : ${a.reg.reason}` }}</p>
    </template>
  </div>
  <p v-else class="my-[1em] flex flex-col items-start gap-2 text-muted">Aucun compte configuré</p>
</template>
