<script setup lang="ts">
import { computed } from "vue";
import { Moon, Sun } from "lucide-vue-next";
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
    class="gp-pressable relative inline-flex h-[var(--gp-control-h)] w-[var(--gp-control-h)] items-center justify-center rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
    :aria-label="isDark ? '切换到白日模式' : '切换到夜晚模式'"
    :title="isDark ? '切换到白日模式' : '切换到夜晚模式'"
    @click="(e) => emit('toggle', e)"
  >
    <Moon
      class="h-3.5 w-3.5 transition-[transform,opacity] duration-200 ease-out"
      :class="isDark ? 'scale-100 rotate-0 opacity-100' : 'scale-50 -rotate-45 opacity-0'"
      aria-hidden="true"
    />
    <Sun
      class="absolute h-3.5 w-3.5 transition-[transform,opacity] duration-200 ease-out"
      :class="isDark ? 'scale-50 rotate-45 opacity-0' : 'scale-100 rotate-0 opacity-100'"
      aria-hidden="true"
    />
  </button>
</template>
