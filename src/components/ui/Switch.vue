<script setup lang="ts">
import type { HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

// Wallo's switch; its own <label> makes the track clickable (only the switch, not the row). `class` goes to the wrapper, other attributes to the hidden checkbox.
defineOptions({ inheritAttrs: false });
const model = defineModel<boolean>({ required: true });
const props = defineProps<{ class?: HTMLAttributes["class"] }>();
</script>

<template>
    <label :class="cn('relative shrink-0 cursor-pointer', props.class)">
        <input v-bind="$attrs" v-model="model" type="checkbox" role="switch" class="peer absolute h-px w-px opacity-0" />
        <span
            class="block h-6 w-11 rounded-full border bg-input transition-[border-color,background-color] hover:border-accent/60 hover:after:bg-white peer-checked:border-accent peer-checked:bg-accent/50 peer-focus-visible:ring-3 peer-focus-visible:ring-cyan/30 after:m-[3px] after:block after:size-4 after:rounded-full after:bg-muted after:transition-[translate,background-color] after:content-[''] peer-checked:after:translate-x-5 peer-checked:after:bg-white"
        ></span>
    </label>
</template>
