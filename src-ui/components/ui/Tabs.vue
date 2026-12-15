<script setup lang="ts" generic="T extends string">
import { useTemplateRef, type HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

// Tab headings, in the text style of SectionTitle; the parent shows the panel of the picked one. `label` is the group's accessible name.
const model = defineModel<T>({ required: true });
const props = defineProps<{ tabs: { value: T; label: string }[]; label: string; class?: HTMLAttributes["class"] }>();
const root = useTemplateRef("root");

// One tab stop for the group; Left and Right pick the neighbour, wrapping around.
function move(step: number) {
    const i = (props.tabs.findIndex((x) => x.value === model.value) + step + props.tabs.length) % props.tabs.length;
    model.value = props.tabs[i].value;
    (root.value!.children[i] as HTMLElement).focus();
}
</script>

<template>
    <div ref="root" role="tablist" :aria-label="label" :class="cn('flex gap-4', props.class)" @keydown.left.prevent="move(-1)" @keydown.right.prevent="move(1)">
        <button
            v-for="x in tabs"
            :key="x.value"
            type="button"
            role="tab"
            :aria-selected="x.value === model"
            :tabindex="x.value === model ? 0 : -1"
            class="cursor-pointer border-0 border-b-2 bg-transparent px-0 pt-0 pb-1 font-sans text-2xs font-semibold tracking-[0.06em] uppercase focus-visible:outline-1 focus-visible:outline-cyan"
            :class="x.value === model ? 'border-accent text-accent-hi' : 'border-transparent text-muted hover:text-text'"
            @click="model = x.value"
        >
            {{ x.label }}
        </button>
    </div>
</template>
