<script setup lang="ts">
import { Mail, Phone } from "@lucide/vue";
import { computed, ref, useTemplateRef } from "vue";
import { dial, keyTone, voicemail } from "../lib/api";
import { t } from "../lib/i18n";
import { store } from "../lib/state";
import ContactInput from "./ContactInput.vue";
import Keypad from "./Keypad.vue";
import KeypadToggle from "./KeypadToggle.vue";
import Badge from "./ui/Badge.vue";
import Button from "./ui/Button.vue";
import Card from "./ui/Card.vue";
import Vr from "./ui/Vr.vue";

const number = ref("");
const field = useTemplateRef("field");
const newMessages = computed(() => store.app.accounts.find((a) => a.isDefault)?.voicemailNew ?? 0);
const voicemailLabel = computed(() => t("dial.voicemailLabel", { count: newMessages.value }, newMessages.value));

function submit() {
    const n = number.value.trim();
    if (!n || field.value?.suggestName()) return;
    store.error = null;
    dial(null, n).then(() => (number.value = ""), store.fail);
}
</script>

<template>
    <Card>
        <!-- h-25 = the keypad's height (4 keys of 22px + gaps): the strip keeps one height whatever is shown (CallPanel too). -->
        <form class="flex h-25 items-center gap-3.5" @submit.prevent="submit">
            <!-- Full height, action row at the bottom, like CallPanel. -->
            <div class="flex min-w-0 flex-1 flex-col justify-between gap-1.5 self-stretch">
                <ContactInput ref="field" v-model="number" :account="store.account?.key ?? ''" :placeholder="t('dial.placeholder')" :aria-label="t('dial.label')" autocomplete="off" />
                <!-- Same layout as the in-call action row. -->
                <div class="flex gap-1.5">
                    <Button type="submit" size="compact" :disabled="!number.trim()"><Phone :size="16" aria-hidden="true" />{{ t("dial.call") }}</Button>
                    <Button size="icon" class="relative" :disabled="store.app.calls.length > 0" :aria-label="voicemailLabel" :title="voicemailLabel" @click="store.run(voicemail())">
                        <Mail :size="16" aria-hidden="true" />
                        <Badge :count="newMessages" />
                    </Button>
                    <Vr />
                    <KeypadToggle />
                </div>
            </div>
            <Keypad v-if="store.keypad" class="border-l pl-3.5" @key="(k) => ((number += k), store.run(keyTone(k)))" />
        </form>
    </Card>
</template>
