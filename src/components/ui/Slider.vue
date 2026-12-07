<script setup lang="ts">
// Native range with its value as "NN %". The model follows the drag (input); listen to `change` to act on release.
// Other attributes (change, disabled...) fall through to the input.
defineOptions({ inheritAttrs: false });
const value = defineModel<number>({ required: true });
const { min = 0, max = 100, step = 1, label } = defineProps<{ min?: number; max?: number; step?: number; label: string }>();
</script>

<template>
  <span class="flex w-64 shrink-0 items-center gap-3">
    <input
      v-bind="$attrs"
      v-model.number="value"
      type="range"
      :min="min"
      :max="max"
      :step="step"
      :aria-label="label"
      :aria-valuetext="`${value} %`"
      :style="{ '--fill': `${((value - min) / (max - min)) * 100}%` }"
      class="m-0 h-1.5 min-w-0 flex-1 cursor-pointer appearance-none rounded-full bg-[linear-gradient(to_right,var(--color-accent)_var(--fill),var(--color-line2)_var(--fill))] outline-none focus-visible:ring-3 focus-visible:ring-cyan/30 disabled:cursor-not-allowed [&::-webkit-slider-thumb]:size-4 [&::-webkit-slider-thumb]:appearance-none [&::-webkit-slider-thumb]:rounded-full [&::-webkit-slider-thumb]:border [&::-webkit-slider-thumb]:border-accent-hi [&::-webkit-slider-thumb]:bg-white [&::-webkit-slider-thumb]:transition-transform hover:[&::-webkit-slider-thumb]:scale-110"
    />
    <span class="w-11 text-right text-muted tabular-nums" aria-hidden="true">{{ value }} %</span>
  </span>
</template>
