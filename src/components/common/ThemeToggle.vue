<script setup lang="ts">
import { computed } from "vue";
import { useTheme } from "@/composables/useTheme";

const emit = defineEmits<{
  toggle: [event: MouseEvent];
}>();

const { resolvedTheme } = useTheme();
const isDark = computed(() => resolvedTheme.value === "dark");
</script>

<template>
  <button
    type="button"
    class="gp-pressable relative inline-flex h-7 w-7 items-center justify-center rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
    :aria-label="isDark ? '切换到白日模式' : '切换到夜晚模式'"
    :title="isDark ? '切换到白日模式' : '切换到夜晚模式'"
    @click="(e) => emit('toggle', e)"
  >
    <svg
      class="h-4 w-4 overflow-visible"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.8"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <defs>
        <mask id="gp-moon-mask">
          <rect x="0" y="0" width="24" height="24" fill="white" />
          <circle
            :cx="isDark ? 17 : 26"
            :cy="isDark ? 7 : 2"
            :r="isDark ? 6 : 0"
            fill="black"
            class="transition-[cx,cy,r] duration-300 ease-out"
          />
        </mask>
      </defs>
      <circle
        cx="12"
        cy="12"
        :r="isDark ? 7.5 : 4.5"
        fill="currentColor"
        mask="url(#gp-moon-mask)"
        class="transition-[r] duration-300 ease-out"
      />
      <g
        :class="isDark ? 'scale-0 opacity-0 rotate-45' : 'scale-100 opacity-100 rotate-0'"
        class="origin-center transition-[transform,opacity] duration-300 ease-out"
      >
        <line x1="12" y1="2" x2="12" y2="4.2" />
        <line x1="12" y1="19.8" x2="12" y2="22" />
        <line x1="4.93" y1="4.93" x2="6.49" y2="6.49" />
        <line x1="17.51" y1="17.51" x2="19.07" y2="19.07" />
        <line x1="2" y1="12" x2="4.2" y2="12" />
        <line x1="19.8" y1="12" x2="22" y2="12" />
        <line x1="4.93" y1="19.07" x2="6.49" y2="17.51" />
        <line x1="17.51" y1="6.49" x2="19.07" y2="4.93" />
      </g>
    </svg>
  </button>
</template>
