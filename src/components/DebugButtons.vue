<script setup lang="ts">
import { Phone } from "@lucide/vue";
import Button from "./ui/Button.vue";
import SettingsGroup from "./ui/SettingsGroup.vue";

// Dev-only gallery of every Button variant and size (Settings > Debug). Names are identifiers, not UI text.
const VARIANTS = ["default", "primary", "ghost", "on", "danger"] as const;
const SIZES = ["md", "sm", "icon", "compact", "tight", "key"] as const;
</script>

<template>
  <SettingsGroup v-for="v in VARIANTS" :key="v" :heading="v">
    <div v-for="disabled in [false, true]" :key="String(disabled)" class="flex flex-wrap items-center gap-2 p-3">
      <Button v-for="s in SIZES" :key="s" :variant="v" :size="s" :disabled="disabled">
        <template v-if="s === 'icon'"><Phone :size="16" aria-hidden="true" /></template>
        <template v-else-if="s === 'key'">5</template>
        <template v-else><Phone :size="14" aria-hidden="true" />{{ s }}{{ disabled ? " (disabled)" : "" }}</template>
      </Button>
    </div>
  </SettingsGroup>
</template>
