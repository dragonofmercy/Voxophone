<script setup lang="ts">
import { computed } from "vue";
import { setDefaultAccount } from "../lib/api";
import { t } from "../lib/i18n";
import { store } from "../lib/state";
import type { RegView } from "../lib/types";
import Select from "./ui/Select.vue";
import StatusDot from "./ui/StatusDot.vue";

const regText = (kind: RegView["kind"]) => t(`accounts.reg.${kind}`);
const REG_TONE = { off: "grey", registering: "warn", ok: "ok", failed: "danger" } as const;

// The number in grey after the name, unless the label already is the number.
const number = (a: { key: string; label: string }) => {
    const ext = store.config.accounts.find((c) => c.key === a.key)?.extension;
    return ext && ext !== a.label ? ext : "";
};

const accounts = computed(() => store.app.accounts);
const options = computed(() => accounts.value.map((a) => ({ ...a, value: a.key })));
const current = computed(() => accounts.value.find((a) => a.isDefault) ?? accounts.value[0]);
const RANK: Record<RegView["kind"], number> = { ok: 0, registering: 1, off: 2, failed: 3 };
// The closed bar shows the worst registration of all accounts: a failing non-default account must not go unnoticed.
const worst = computed(() => accounts.value.reduce<RegView>((w, a) => (RANK[a.reg.kind] > RANK[w.kind] ? a.reg : w), { kind: "ok" }));

// Picking the current default does nothing: there is always exactly one default.
function pick(key: string) {
    if (key !== current.value?.key) store.run(setDefaultAccount(key));
}
</script>

<template>
    <div v-if="current">
        <template v-if="accounts.length > 1">
            <Select :model-value="current.key" :options="options" :label="t('accounts.picker')" @update:model-value="pick">
                <template #value>
                    <StatusDot :tone="REG_TONE[worst.kind]" :label="regText(worst.kind)" />
                    <span class="min-w-0 flex-1 truncate"
                        >{{ current.label }}<span v-if="number(current)" class="ml-1.5 font-normal text-muted">{{ number(current) }}</span></span
                    >
                    <span class="text-sm text-muted">{{ t("accounts.count", { count: accounts.length }) }}</span>
                </template>
                <template #option="{ option: a }">
                    <StatusDot :tone="REG_TONE[a.reg.kind]" :label="regText(a.reg.kind)" /><span class="min-w-0 flex-1 truncate"
                        >{{ a.label }}<span v-if="number(a)" class="ml-1.5 font-normal text-muted">{{ number(a) }}</span></span
                    >
                </template>
            </Select>
        </template>
        <div v-else class="flex h-8.5 w-full items-center gap-2 rounded-md border border-input bg-input px-2.5 text-left font-sans text-base font-medium text-text">
            <StatusDot :tone="REG_TONE[worst.kind]" :label="regText(worst.kind)" /><span class="min-w-0 flex-1 truncate"
                >{{ current.label }}<span v-if="number(current)" class="ml-1.5 font-normal text-muted">{{ number(current) }}</span></span
            >
        </div>
        <template v-for="a in accounts" :key="a.key">
            <p v-if="a.reg.kind === 'failed'" class="selectable mt-1 mb-0 text-sm text-danger">{{ a.key === current.key ? a.reg.reason : t("accounts.failed", { name: a.label, reason: a.reg.reason }) }}</p>
        </template>
    </div>
    <p v-else class="my-[1em] flex flex-col items-start gap-2 text-muted">{{ store.config.accounts.length ? t("accounts.allDisabled") : t("common.noAccount") }}</p>
</template>
