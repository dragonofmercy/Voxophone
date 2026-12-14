<script setup lang="ts">
import { computed, onUnmounted, ref, useTemplateRef, watchEffect, type Directive } from "vue";
import { blindTransfer, completeAttended, dial, hangup, hold } from "../lib/api";
import { t } from "../lib/i18n";
import { store, who } from "../lib/state";
import type { CallView } from "../lib/types";
import ContactInput from "./ContactInput.vue";
import Button from "./ui/Button.vue";
import Card from "./ui/Card.vue";
import ErrorMessage from "./ui/ErrorMessage.vue";
import SectionTitle from "./ui/SectionTitle.vue";

// Non-modal on purpose: the BLF grid stays clickable to fill the target.
// `call` is the call to transfer; during a supervised transfer it is on hold and the call panel controls the consult call.
const { call } = defineProps<{ call: CallView }>();

// Focus the target field each time it appears (autofocus only works on page load outside a modal dialog).
// On a component, `el` is its root element: the wrapper of the <input>.
const vFocus: Directive<HTMLElement> = { mounted: (el) => el.querySelector("input")?.focus() };

let seen = false;
/** `failedDials` when the consult call was dialed: a higher count means it could not be placed. */
let failedAt = 0;
/** REFER sent: wait for the outcome. Success ends both calls (the panel closes), a refusal sets the error on `call`. */
const completing = ref(false);
/** The server may never send the outcome (e.g. the consult party hung up meanwhile): give the calls back after this long. */
const OUTCOME_TIMEOUT = 10_000;
let timer: number | undefined;
onUnmounted(() => clearTimeout(timer));
const consult = computed(() => store.consult);

watchEffect(() => {
    const t = store.transfer;
    if (!t?.consulting) return;
    if (completing.value) {
        // Refused: back to the consult, both calls stay controllable and the error shows below.
        if (call.error) completing.value = false;
    } else if (consult.value) seen = true;
    else if (seen) {
        // Consult call gone (refused, hung up): back to choosing a target, the first call stays held.
        seen = false;
        t.consulting = false;
    } else if (store.app.failedDials !== failedAt) {
        // The consult call could not be placed: leave consult mode and resume the first call.
        t.consulting = false;
        store.run(hold(call.call, false));
    }
});

const field = useTemplateRef("field");
const target = computed(() => store.transfer?.target.trim() ?? "");

function direct() {
    if (field.value?.suggestName()) return;
    store.run(blindTransfer(call.call, target.value));
    store.transfer = null;
}

function supervised() {
    const t = store.transfer;
    if (!t || field.value?.suggestName()) return;
    const first = call.call;
    failedAt = store.app.failedDials;
    seen = false;
    t.consulting = true;
    store.error = null;
    // A rejected hold or dial: leave consult mode and resume the first call.
    hold(first, true)
        .then(() => dial(call.key, target.value))
        .catch((e) => {
            store.fail(e);
            t.consulting = false;
            hold(first, false).catch(store.fail);
        });
}

function complete() {
    const c = consult.value;
    if (!c) return;
    // The backend clears it too, but a stale "Transfert refusé" must not end the wait before that state arrives.
    const first = store.app.calls.find((x) => x.call === call.call);
    if (first) first.error = null;
    completing.value = true;
    store.error = null;
    clearTimeout(timer);
    timer = window.setTimeout(() => {
        if (!completing.value) return;
        completing.value = false;
        store.error = t("call.transferFailed");
    }, OUTCOME_TIMEOUT);
    completeAttended(call.call, c.call).catch((e) => {
        store.fail(e);
        completing.value = false;
    });
}

// Back to the first call: drop the consult call and resume.
function cancel() {
    if (store.transfer?.consulting) {
        if (consult.value) store.run(hangup(consult.value.call));
        store.run(hold(call.call, false));
    }
    store.transfer = null;
}
</script>

<template>
    <!-- Escape only when focus is inside the panel. -->
    <Card v-if="store.transfer" role="dialog" :aria-label="t('transfer.title')" tabindex="-1" @keydown="(e: KeyboardEvent) => e.key === 'Escape' && !completing && cancel()">
        <SectionTitle>{{ t("transfer.title") }}</SectionTitle>
        <template v-if="!store.transfer.consulting">
            <ContactInput ref="field" v-model="store.transfer.target" v-focus :account="call.key" :placeholder="t('transfer.placeholder')" :aria-label="t('transfer.label')" autocomplete="off" />
            <div class="mt-2 flex gap-1.5">
                <Button variant="primary" size="tight" class="flex-1 justify-center" :disabled="!target" @click="direct">{{ t("transfer.blind") }}</Button>
                <Button size="tight" class="flex-1 justify-center" :disabled="!target" @click="supervised">{{ t("transfer.attended") }}</Button>
            </div>
            <Button class="mt-1.5 w-full justify-center" @click="cancel">{{ t("common.close") }}</Button>
        </template>
        <p v-else-if="completing" class="m-0 text-muted">{{ t("transfer.completing") }}</p>
        <template v-else>
            <p class="m-0 text-muted">{{ t("transfer.consulting", { status: consult ? `${who(consult)} - ${consult.phase === "confirmed" ? t("transfer.online") : t("transfer.dialing")}` : t("transfer.dialing") }) }}</p>
            <div class="mt-2 flex gap-1.5">
                <Button v-if="consult?.phase === 'confirmed'" variant="primary" size="tight" class="flex-1 justify-center" @click="complete">{{ t("transfer.complete") }}</Button>
                <Button size="tight" class="flex-1 justify-center" @click="cancel">{{ t("common.cancel") }}</Button>
            </div>
        </template>
        <!-- While consulting, the call panel shows the consult call: errors of the held call (e.g. a refused transfer) show here. -->
        <ErrorMessage v-if="store.transfer.consulting && call.error" class="selectable mt-2">{{ call.error }}</ErrorMessage>
    </Card>
</template>
