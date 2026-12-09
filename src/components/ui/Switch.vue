<script setup lang="ts">
// Wallo's switch, meant to sit inside a <label> (hovering the label highlights the track). Attributes fall through to the hidden checkbox.
defineOptions({ inheritAttrs: false });
const model = defineModel<boolean>({ required: true });
</script>

<template>
    <span class="relative shrink-0">
        <input v-bind="$attrs" v-model="model" type="checkbox" role="switch" class="peer absolute h-px w-px opacity-0" />
        <span
            class="block h-6 w-11 rounded-xl border bg-input transition-all in-[label:hover]:border-accent peer-checked:border-accent-hi peer-checked:bg-accent/50 peer-focus-visible:ring-3 peer-focus-visible:ring-cyan/30 after:m-[3px] after:block after:size-4 after:rounded-full after:bg-muted after:transition-all after:content-[''] peer-checked:after:translate-x-5 peer-checked:after:bg-white"
        ></span>
    </span>
</template>
