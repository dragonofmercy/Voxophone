<script setup lang="ts">
import { Phone } from "@lucide/vue";
import { ref } from "vue";
import Button from "./ui/Button.vue";
import Input from "./ui/Input.vue";
import LinkButton from "./ui/LinkButton.vue";
import Select from "./ui/Select.vue";
import SettingsGroup from "./ui/SettingsGroup.vue";

// Dev-only gallery of the ui/ components and their variants (Settings > Debug). Texts are samples, not UI text.
const VARIANTS = ["default", "primary", "ghost", "on", "danger"] as const;
const SIZES = ["md", "sm", "icon", "compact", "tight", "tile", "key"] as const;
const text = ref("Text");
const empty = ref("");
const few = ref("b");
const many = ref("3");
const FEW = ["a", "b", "c"].map((v) => ({ value: v, label: `Option ${v.toUpperCase()}` }));
const MANY = Array.from({ length: 12 }, (_, i) => ({ value: String(i), label: `Option ${i} with a rather long label that should be truncated` }));
</script>

<template>
    <SettingsGroup v-for="v in VARIANTS" :key="v" :heading="`Button ${v}`">
        <div v-for="disabled in [false, true]" :key="String(disabled)" class="flex flex-wrap items-center gap-2 p-3">
            <Button v-for="s in SIZES" :key="s" :variant="v" :size="s" :disabled="disabled">
                <template v-if="s === 'icon'"><Phone :size="16" aria-hidden="true" /></template>
                <template v-else-if="s === 'key'">5</template>
                <template v-else><Phone :size="14" aria-hidden="true" />{{ s }}{{ disabled ? " (disabled)" : "" }}</template>
            </Button>
        </div>
    </SettingsGroup>

    <SettingsGroup heading="Input">
        <div class="flex flex-wrap items-center gap-2 p-3">
            <Input v-model="text" class="w-48" aria-label="value" />
            <Input v-model="empty" class="w-48" placeholder="Placeholder" aria-label="placeholder" />
            <Input v-model="text" class="w-48" type="password" aria-label="password" />
            <Input v-model="text" class="w-48" disabled aria-label="disabled" />
        </div>
    </SettingsGroup>

    <SettingsGroup heading="Select">
        <div class="flex flex-wrap items-center gap-2 p-3">
            <Select v-model="few" class="w-48" :options="FEW" label="few options" />
            <Select v-model="many" class="w-64" :options="MANY" label="many options" />
        </div>
    </SettingsGroup>

    <SettingsGroup heading="LinkButton">
        <div class="flex flex-wrap items-center gap-4 p-3">
            <LinkButton>Link</LinkButton>
            <LinkButton disabled>Link (disabled)</LinkButton>
        </div>
    </SettingsGroup>
</template>
