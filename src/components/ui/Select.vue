<script setup lang="ts" generic="O extends { value: string; label: string }">
import { computed, onMounted, onUnmounted, ref, useTemplateRef, type HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

// Wallo's Select: a native select does not follow the dark theme. Slots `value` (closed field) and `option` get the option object, for richer content than the label.
const value = defineModel<string>({ required: true });
const props = defineProps<{ options: O[]; label: string; class?: HTMLAttributes["class"] }>();
defineSlots<{ value?(p: { option: O | undefined }): unknown; option?(p: { option: O }): unknown }>();
const open = ref(false);
const root = useTemplateRef("root");

const selected = computed(() => props.options.find((o) => o.value === value.value));

// The window clips anything outside it: open upward when the list does not fit below.
const up = ref(false);
function toggle() {
    if (!open.value) {
        const r = root.value!.getBoundingClientRect();
        const need = Math.min(props.options.length * 32 + 16, 210);
        up.value = window.innerHeight - r.bottom < need && r.top > window.innerHeight - r.bottom;
    }
    open.value = !open.value;
}

function pick(v: string) {
    value.value = v;
    open.value = false;
}

function click(e: MouseEvent) {
    if (open.value && !root.value!.contains(e.target as Node)) open.value = false;
}

// Escape closes the list only, not the dialog around it.
function key(e: KeyboardEvent) {
    if (open.value && e.key === "Escape") {
        e.preventDefault();
        open.value = false;
    }
}

onMounted(() => {
    window.addEventListener("click", click);
    window.addEventListener("keydown", key);
});
onUnmounted(() => {
    window.removeEventListener("click", click);
    window.removeEventListener("keydown", key);
});
</script>

<template>
    <div ref="root" :class="cn('relative min-w-0', props.class)">
        <button
            type="button"
            class="flex h-8.5 w-full cursor-pointer items-center gap-2.5 rounded-md border border-input bg-input pr-2.5 pl-3 text-left font-sans text-base font-medium text-text focus-visible:border-cyan focus-visible:outline-none focus-visible:ring-3 focus-visible:ring-cyan/15"
            :aria-label="label"
            aria-haspopup="listbox"
            :aria-expanded="open"
            @click="toggle"
        >
            <slot name="value" :option="selected"
                ><span class="min-w-0 flex-1 truncate">{{ selected?.label }}</span></slot
            >
            <span class="size-1.75 border-r-2 border-b-2 border-muted transition-transform" :class="open ? 'mt-1 rotate-225' : '-mt-1 rotate-45'" aria-hidden="true"></span>
        </button>
        <div v-if="open" class="absolute right-0 left-0 z-20 max-h-50 overflow-y-auto rounded-md border bg-card p-1.25 shadow-[0_14px_34px_rgba(0,0,0,0.55)]" :class="up ? 'bottom-9.5' : 'top-9.5'" role="listbox" :aria-label="label">
            <button
                v-for="o in options"
                :key="o.value"
                type="button"
                role="option"
                :aria-selected="o.value === value"
                class="flex h-8 w-full cursor-pointer items-center gap-2 rounded-sm border-0 px-2.5 text-left font-sans text-base font-medium"
                :class="o.value === value ? 'bg-accent/24 text-white' : 'bg-transparent text-text hover:bg-accent/16'"
                @click="pick(o.value)"
            >
                <slot name="option" :option="o"
                    ><span class="min-w-0 flex-1 truncate">{{ o.label }}</span></slot
                >
            </button>
        </div>
    </div>
</template>
