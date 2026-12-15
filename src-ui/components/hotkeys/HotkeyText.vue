<script setup lang="ts">
import type { Hotkey } from "../../lib/types";

// Target and label of a tile: the target hidden by showTarget only when there is a label to show instead.
defineProps<{ hotkey: Hotkey }>();
</script>

<template>
    <span class="flex min-w-0 flex-col items-start gap-0.5">
        <span v-if="hotkey.name" class="max-w-full truncate" :class="{ 'text-muted': hotkey.showTarget }">{{ hotkey.name }}</span>
        <span v-if="hotkey.showTarget || !hotkey.name" class="max-w-full truncate text-2xs">{{ hotkey.target }}</span>
    </span>
</template>
