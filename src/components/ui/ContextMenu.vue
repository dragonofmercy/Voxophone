<script setup lang="ts">
import type { Component } from "vue";
import { ChevronRight } from "@lucide/vue";
import { computed, nextTick, onMounted, onUnmounted, shallowRef, useTemplateRef, type HTMLAttributes } from "vue";
import { cn } from "../../lib/utils";

export interface MenuItem {
    label: string;
    icon?: Component;
    disabled?: boolean;
    /** Tooltip, also read before the label. */
    title?: string;
    action?: () => void;
    /** Opens a submenu instead of running `action` (one level only). */
    children?: MenuItem[];
}

// Right-click menu at (x, y) in the window, in the top layer like Select's list; the parent shows it with v-if and hides it on `close`.
const props = defineProps<{ items: MenuItem[]; x: number; y: number; label: string; class?: HTMLAttributes["class"] }>();
const emit = defineEmits<{ close: [] }>();
const BOX = "fixed inset-auto m-0 min-w-44 rounded-md border bg-card p-1.25 text-text shadow-[0_14px_34px_rgba(0,0,0,0.55)]";
const ITEM =
    "flex h-8 w-full cursor-pointer items-center gap-2 rounded-sm border-0 bg-transparent px-2.5 text-left font-sans text-base font-medium text-text hover:enabled:bg-accent/16 focus-visible:bg-accent/16 focus-visible:outline-none disabled:cursor-default disabled:opacity-50";
const menu = useTemplateRef("menu");

function pick(item: MenuItem) {
    emit("close");
    item.action?.();
}

// The submenu is inside the menu element, so a click in it is not one elsewhere.
const sub = shallowRef<{ label: string; button: HTMLElement } | null>(null);
/** Read from the items, so it closes when its item gets disabled (a call comes in). */
const opened = computed(() => props.items.find((i) => i.label === sub.value?.label && i.children && !i.disabled));
const subMenu = useTemplateRef("subMenu");
const inSub = () => !!subMenu.value?.contains(document.activeElement);
const buttons = (of: HTMLElement) => [...of.querySelectorAll<HTMLButtonElement>(":scope > button:enabled")];

/** Opens the submenu of `item` next to its button, or closes the open one when it has none. `focus` moves to its first item. */
async function show(item: MenuItem, button: HTMLElement, focus: boolean) {
    clearTimeout(timer);
    if (opened.value?.label !== item.label) {
        if (inSub()) button.focus();
        sub.value = item.children ? { label: item.label, button } : null;
        await nextTick();
        const m = subMenu.value;
        if (!m) return;
        m.showPopover();
        const r = button.getBoundingClientRect();
        const s = m.getBoundingClientRect();
        m.style.left = `${r.right + 2 + s.width > window.innerWidth ? Math.max(0, r.left - 2 - s.width) : r.right + 2}px`;
        m.style.top = `${Math.max(0, Math.min(r.top - 6, window.innerHeight - s.height))}px`;
    }
    if (focus && subMenu.value) buttons(subMenu.value)[0]?.focus();
}
// A short wait while one is open: the way to its items can cross another item.
let timer: number | undefined;
function hover(item: MenuItem, e: PointerEvent) {
    const button = e.currentTarget as HTMLElement;
    clearTimeout(timer);
    timer = window.setTimeout(() => show(item, button, false), opened.value ? 250 : 0);
}
const keep = () => clearTimeout(timer);
function closeSub() {
    sub.value?.button.focus();
    sub.value = null;
}

// Arrows move between the enabled items and in or out of a submenu, Escape closes; any click, scroll, resize or focus loss elsewhere closes too.
function key(e: KeyboardEvent) {
    const items = buttons(inSub() ? subMenu.value! : menu.value!);
    const i = items.indexOf(document.activeElement as HTMLButtonElement);
    if (inSub() && (e.key === "Escape" || e.key === "ArrowLeft")) closeSub();
    else if (e.key === "ArrowRight" && items[i]?.ariaHasPopup) items[i].click();
    else if (e.key === "Escape") emit("close");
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
    clearTimeout(timer);
    for (const [type, f, capture] of EVENTS) window.removeEventListener(type, f, capture);
});
</script>

<template>
    <div ref="menu" popover="manual" role="menu" :aria-label="label" :class="cn(BOX, props.class)" @keydown="key" @contextmenu.prevent>
        <button
            v-for="item in items"
            :key="item.label"
            type="button"
            role="menuitem"
            :disabled="item.disabled"
            :title="item.title"
            :aria-haspopup="item.children ? 'menu' : undefined"
            :aria-expanded="item.children ? opened === item : undefined"
            :class="cn(ITEM, opened === item && 'bg-accent/16')"
            @click="item.children ? show(item, $event.currentTarget as HTMLElement, true) : pick(item)"
            @pointerenter="hover(item, $event)"
        >
            <component :is="item.icon" v-if="item.icon" :size="14" class="flex-none text-muted" aria-hidden="true" />
            {{ item.label }}
            <ChevronRight v-if="item.children" :size="14" class="-mr-1 ml-auto flex-none text-muted" aria-hidden="true" />
        </button>
        <div v-if="opened" :key="opened.label" ref="subMenu" popover="manual" role="menu" :aria-label="opened.label" :class="BOX" @pointerenter="keep">
            <button v-for="item in opened.children" :key="item.label" type="button" role="menuitem" :disabled="item.disabled" :title="item.title" :aria-label="item.title && `${item.title} ${item.label}`" :class="ITEM" @click="pick(item)">
                <component :is="item.icon" v-if="item.icon" :size="14" class="flex-none text-muted" aria-hidden="true" />
                {{ item.label }}
            </button>
        </div>
    </div>
</template>
