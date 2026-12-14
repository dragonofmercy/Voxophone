<script setup lang="ts">
import { computed, onUnmounted, ref, useId, useTemplateRef, watch, type HTMLAttributes } from "vue";
import { holds, numbers, search, visible } from "../lib/contacts";
import { cn } from "../lib/utils";
import Input from "./ui/Input.vue";

// Number field suggesting the contacts the account sees while typing; picking one puts its number in the field and never dials.
// `class` goes to the wrapper, the other attributes to the <input>.
defineOptions({ inheritAttrs: false });
const value = defineModel<string>({ required: true });
const props = defineProps<{ account: string; class?: HTMLAttributes["class"] }>();
const id = useId();
const root = useTemplateRef("root");
const list = useTemplateRef("list");

/** Text the list is open for: the last one typed, blank once closed. A value set from outside (keypad, hotkey) differs, so it shows no list. */
const query = ref("");
const active = ref(-1);

const hasLetter = (s: string) => /\p{L}/u.test(s);

/** One option per number, at most 6. Without a letter the text is a number: only the numbers containing it. */
function suggest(text: string) {
    if (text.trim().length < 2) return [];
    const fits = (number: string) => hasLetter(text) || holds(number, text);
    return search(visible(props.account), text)
        .flatMap((c) => [...new Set(numbers(c).map((n) => n.number))].filter(fits).map((number) => ({ key: `${c.id} ${number}`, name: c.name, company: c.company, number })))
        .slice(0, 6);
}
const options = computed(() => (value.value === query.value ? suggest(query.value) : []));
/** Active option, kept in range when the contacts change under an open list. */
const current = computed(() => Math.min(active.value, options.value.length - 1));

function type(text: string) {
    value.value = text;
    query.value = text;
    // A name cannot be dialed: Enter picks its first suggestion. A number is dialed as typed unless an option is chosen.
    active.value = hasLetter(text) ? 0 : -1;
}
const close = () => (query.value = "");
function pick(number: string) {
    value.value = number;
    close();
}

/** For the parent, before it dials or transfers: true when the text is a name with suggestions, then shown again instead. */
function suggestName() {
    if (!hasLetter(value.value) || !suggest(value.value).length) return false;
    root.value!.querySelector("input")!.focus();
    type(value.value);
    return true;
}
defineExpose({ suggestName });

function key(e: KeyboardEvent) {
    const n = options.value.length;
    if (!n) {
        // List closed over a name (Escape, focus lost): Enter shows it again instead of dialing the name.
        if (e.key !== "Enter" || !suggestName()) return;
    } else if (e.key === "ArrowDown") active.value = (current.value + 1) % n;
    else if (e.key === "ArrowUp") active.value = current.value > 0 ? current.value - 1 : n - 1;
    else if (e.key === "Escape") {
        // Closes the list only, not the transfer panel around it.
        e.stopPropagation();
        close();
    } else if (e.key === "Enter" && current.value >= 0) pick(options.value[current.value].number);
    else {
        if (e.key === "Enter") close();
        return;
    }
    e.preventDefault();
}

// Popover in the top layer, placed by hand under the field, upward when it does not fit below (as in ui/Select).
const place = ref<Record<string, string>>({});
watch(options, (o) => {
    listen(o.length > 0);
    if (!o.length) return;
    const r = root.value!.getBoundingClientRect();
    const below = window.innerHeight - r.bottom;
    const up = below < o.length * 32 + 16 && r.top > below;
    place.value = { left: `${r.left}px`, width: `${r.width}px`, ...(up ? { bottom: `${window.innerHeight - r.top + 4}px` } : { top: `${r.bottom + 4}px` }) };
});
watch(list, (el) => el?.showPopover());

// The list does not follow the field: close it when anything around scrolls (not the text inside the field), or the window resizes.
function moved(e: Event) {
    if (!(e.target instanceof Node && root.value?.contains(e.target))) close();
}
// Window listeners only while the list is open.
function listen(on: boolean) {
    const change = on ? "addEventListener" : "removeEventListener";
    window[change]("scroll", moved, true);
    window[change]("resize", moved);
}
onUnmounted(() => listen(false));
</script>

<template>
    <div ref="root" :class="cn('flex min-w-0', props.class)">
        <Input
            v-bind="$attrs"
            :model-value="value"
            class="w-full min-w-0"
            role="combobox"
            aria-autocomplete="list"
            :aria-expanded="options.length > 0"
            :aria-controls="options.length ? id : undefined"
            :aria-activedescendant="current >= 0 ? `${id}-${current}` : undefined"
            @update:model-value="type"
            @keydown="key"
            @blur="close"
        />
        <!-- pointerdown prevented: the field keeps the focus. -->
        <div
            v-if="options.length"
            :id="id"
            ref="list"
            popover="manual"
            class="fixed inset-auto m-0 rounded-md border bg-card p-1.25 text-text shadow-[0_14px_34px_rgba(0,0,0,0.55)]"
            :style="place"
            role="listbox"
            :aria-label="$attrs['aria-label'] as string"
            @pointerdown.prevent
        >
            <div
                v-for="(o, i) in options"
                :id="`${id}-${i}`"
                :key="o.key"
                role="option"
                :aria-selected="i === current"
                class="flex h-8 cursor-pointer items-center gap-2 rounded-sm px-2.5 text-base font-medium"
                :class="i === current ? 'bg-accent/24 text-white' : 'hover:bg-accent/16'"
                @pointerdown.left="pick(o.number)"
            >
                <span class="min-w-0 truncate">{{ o.name }}</span>
                <span class="min-w-0 flex-1 truncate text-muted">{{ o.company }}</span>
                <span class="flex-none tabular-nums">{{ o.number }}</span>
            </div>
        </div>
    </div>
</template>
