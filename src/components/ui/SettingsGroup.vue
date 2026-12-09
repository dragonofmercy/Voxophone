<script setup lang="ts">
// Settings card: an optional heading above, rows (SettingsRow) separated by lines.
defineProps<{ heading?: string }>();
</script>

<template>
    <section class="mb-5">
        <h2 v-if="heading" class="m-0 mb-2 text-sm font-medium text-muted">{{ heading }}</h2>
        <div class="divide-y divide-line rounded-md border border-line bg-card"><slot /></div>
    </section>
</template>
