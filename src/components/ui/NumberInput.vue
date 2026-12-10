<script setup lang="ts">
import { Minus, Plus } from "@lucide/vue";
import { ref, watch, type HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";
import Button from "./Button.vue";

// Whole number field between - and + buttons. Typed text is clamped to [min, max] on change (invalid text restores the value); `change` fires once per committed value.
// Other attributes (aria-label, autocomplete) fall through to the <input>.
defineOptions({ inheritAttrs: false });
const model = defineModel<number>({ required: true });
const props = withDefaults(defineProps<{ min?: number; max?: number; step?: number; decreaseLabel: string; increaseLabel: string; class?: HTMLAttributes["class"] }>(), { min: 0, max: Number.MAX_SAFE_INTEGER, step: 1 });
const emit = defineEmits<{ change: [value: number] }>();

const text = ref(String(model.value));
watch(model, (v) => (text.value = String(v)));

function commit(v: number) {
    const next = Math.min(props.max, Math.max(props.min, v));
    text.value = String(next);
    if (next === model.value) return;
    model.value = next;
    emit("change", next);
}

// Digits only: typed, pasted or dropped text with anything else is refused whole (the caret stays put).
const digitsOnly = (e: InputEvent) => /\D/.test(e.data ?? e.dataTransfer?.getData("text") ?? "") && e.preventDefault();
const typed = () => (/^\d+$/.test(text.value.trim()) ? commit(Number(text.value.trim())) : (text.value = String(model.value)));
</script>

<template>
    <div :class="cn('flex h-8.5 items-center rounded-md border border-input bg-input focus-within:border-accent/50', props.class)">
        <Button variant="text" size="key" class="h-full w-8 justify-center" :aria-label="decreaseLabel" :disabled="model <= min" @click="commit(model - step)"><Minus :size="14" aria-hidden="true" /></Button>
        <input
            v-bind="$attrs"
            v-model="text"
            inputmode="numeric"
            class="h-full w-0 min-w-0 flex-1 border-0 bg-transparent text-center font-sans text-base font-medium text-text tabular-nums focus-visible:outline-none"
            @beforeinput="digitsOnly"
            @change="typed"
            @keydown.up.prevent="commit(model + step)"
            @keydown.down.prevent="commit(model - step)"
        />
        <Button variant="text" size="key" class="h-full w-8 justify-center" :aria-label="increaseLabel" :disabled="model >= max" @click="commit(model + step)"><Plus :size="14" aria-hidden="true" /></Button>
    </div>
</template>
