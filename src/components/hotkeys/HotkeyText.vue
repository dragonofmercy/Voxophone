<script setup lang="ts">
import type { Hotkey } from "../../lib/types";

// Target and label of a tile: the target hidden by showTarget only when there is a label to show instead.
defineProps<{ hotkey: Hotkey }>();
</script>

<template>
    <span v-if="hotkey.showTarget || !hotkey.name">{{ hotkey.target }}</span>
    <span v-if="hotkey.name" class="min-w-0 truncate" :class="{ 'text-muted': hotkey.showTarget }">{{ hotkey.name }}</span>
</template>
