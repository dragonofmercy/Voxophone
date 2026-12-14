<script setup lang="ts" generic="O extends { value: string; label: string }">
import { computed, nextTick, onUnmounted, ref, useTemplateRef, watch, type HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

// Custom select: a native select does not follow the dark theme. Slots `value` (closed field) and `option` get the option object, for richer content than the label.
const value = defineModel<string>({ required: true });
const props = defineProps<{ options: O[]; label: string; class?: HTMLAttributes["class"] }>();
defineSlots<{ value?(p: { option: O | undefined }): unknown; option?(p: { option: O }): unknown }>();
const open = ref(false);
const root = useTemplateRef("root");
const list = useTemplateRef("list");

const selected = computed(() => props.options.find((o) => o.value === value.value));

// The list is a popover: in the top layer, so a dialog around (overflow, modal) cannot clip or cover it.
// Placed by hand under the field (fixed); upward when it does not fit below in the window.
const place = ref<Record<string, string>>({});
function toggle() {
    open.value = !open.value;
    if (!open.value) return;
    const r = root.value!.getBoundingClientRect();
    const need = Math.min(props.options.length * 32 + 16, 210);
    const up = window.innerHeight - r.bottom < need && r.top > window.innerHeight - r.bottom;
    place.value = { left: `${r.left}px`, width: `${r.width}px`, ...(up ? { bottom: `${window.innerHeight - r.top + 4}px` } : { top: `${r.bottom + 4}px` }) };
    nextTick(() => list.value?.showPopover());
}
// The list does not follow the field: close it when anything but the list itself scrolls, or the window resizes.
function close(e: Event) {
    if (!(e.target instanceof Node && list.value?.contains(e.target))) open.value = false;
}

function pick(v: string) {
    value.value = v;
    open.value = false;
}

function click(e: MouseEvent) {
    if (!root.value!.contains(e.target as Node)) open.value = false;
}

// Escape closes the list only, not the dialog (preventDefault) or the pane (captured, stopped) around it.
function key(e: KeyboardEvent) {
    if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        open.value = false;
    }
}

// Window listeners only while the list is open: a closed Select costs nothing.
function listen(on: boolean) {
    if (on) {
        window.addEventListener("click", click);
        window.addEventListener("keydown", key, true);
        window.addEventListener("scroll", close, true);
        window.addEventListener("resize", close);
    } else {
        window.removeEventListener("click", click);
        window.removeEventListener("keydown", key, true);
        window.removeEventListener("scroll", close, true);
        window.removeEventListener("resize", close);
    }
}
watch(open, listen);
onUnmounted(() => listen(false));
</script>

<template>
    <div ref="root" :class="cn('relative min-w-0', props.class)">
        <button
            type="button"
            class="flex h-8.5 w-full cursor-pointer items-center gap-2.5 rounded-md border border-input bg-input pr-2.5 pl-3 text-left font-sans text-base font-medium text-text focus-visible:border-accent/50 focus-visible:outline-none aria-expanded:border-accent/50"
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
        <div v-if="open" ref="list" popover="manual" class="fixed inset-auto m-0 max-h-50 overflow-y-auto rounded-md border bg-card p-1.25 text-text shadow-[0_14px_34px_rgba(0,0,0,0.55)]" :style="place" role="listbox" :aria-label="label">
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
