<script setup lang="ts">
import type { Component } from "vue";
import { nextTick, onMounted, onUnmounted, useTemplateRef, type HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

export interface MenuItem {
    label: string;
    icon?: Component;
    disabled?: boolean;
    action: () => void;
}

// Right-click menu at (x, y) in the window, in the top layer like Select's list; the parent shows it with v-if and hides it on `close`.
const props = defineProps<{ items: MenuItem[]; x: number; y: number; label: string; class?: HTMLAttributes["class"] }>();
const emit = defineEmits<{ close: [] }>();
const menu = useTemplateRef("menu");

function pick(item: MenuItem) {
    emit("close");
    item.action();
}

// Arrows move between the enabled items, Escape closes; any click, scroll, resize or focus loss elsewhere closes too.
function key(e: KeyboardEvent) {
    const items = [...menu.value!.querySelectorAll<HTMLButtonElement>("button:enabled")];
    const i = items.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === "Escape") emit("close");
    else if (e.key === "ArrowDown") items[(i + 1) % items.length]?.focus();
    else if (e.key === "ArrowUp") items[(i - 1 + items.length) % items.length]?.focus();
    else return;
    e.preventDefault();
}
function away(e: Event) {
    if (!(e.target instanceof Node && menu.value?.contains(e.target))) emit("close");
}
const close = () => emit("close");
// Captured (scroll of any element; a contextmenu on another row closes this menu before that row opens its own), except
// blur: captured, it would also catch the focus leaving the row for the menu.
const EVENTS = [
    ["pointerdown", away, true],
    ["contextmenu", away, true],
    ["scroll", close, true],
    ["resize", close, false],
    ["blur", close, false],
] as const;

onMounted(() => {
    const m = menu.value!;
    m.showPopover();
    // Kept inside the window: flipped left / up when it would overflow.
    const r = m.getBoundingClientRect();
    m.style.left = `${props.x + r.width > window.innerWidth ? Math.max(0, props.x - r.width) : props.x}px`;
    m.style.top = `${props.y + r.height > window.innerHeight ? Math.max(0, props.y - r.height) : props.y}px`;
    nextTick(() => m.querySelector<HTMLButtonElement>("button:enabled")?.focus());
    for (const [type, f, capture] of EVENTS) window.addEventListener(type, f, capture);
});
onUnmounted(() => {
    for (const [type, f, capture] of EVENTS) window.removeEventListener(type, f, capture);
});
</script>

<template>
    <div ref="menu" popover="manual" role="menu" :aria-label="label" :class="cn('fixed inset-auto m-0 min-w-44 rounded-md border bg-card p-1.25 text-text shadow-[0_14px_34px_rgba(0,0,0,0.55)]', props.class)" @keydown="key" @contextmenu.prevent>
        <button
            v-for="item in items"
            :key="item.label"
            type="button"
            role="menuitem"
            :disabled="item.disabled"
            class="flex h-8 w-full cursor-pointer items-center gap-2 rounded-sm border-0 bg-transparent px-2.5 text-left font-sans text-base font-medium text-text hover:enabled:bg-accent/16 focus-visible:bg-accent/16 focus-visible:outline-none disabled:cursor-default disabled:opacity-50"
            @click="pick(item)"
        >
            <component :is="item.icon" v-if="item.icon" :size="14" class="flex-none text-muted" aria-hidden="true" />
            {{ item.label }}
        </button>
    </div>
</template>
