<script setup lang="ts">
import type { Component } from "vue";
import { Inbox } from "lucide-vue-next";

defineProps<{
  icon?: Component;
  title: string;
  description?: string;
  actionLabel?: string;
}>();

const emit = defineEmits<{
  action: [];
}>();
</script>

<template>
  <div class="flex flex-col items-center justify-center rounded-[var(--radius-card)] border border-dashed border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 px-6 py-12 text-center">
    <div class="mb-3 flex h-10 w-10 items-center justify-center rounded-full border border-[var(--border-subtle)] bg-[var(--surface-card)] text-[var(--text-muted)]">
      <component :is="icon || Inbox" class="h-5 w-5" />
    </div>
    <h3 class="text-[14px] font-medium text-[var(--text-primary)]">{{ title }}</h3>
    <p
      v-if="description"
      class="mt-1 max-w-[46ch] text-[12px] text-[var(--text-secondary)]"
    >
      {{ description }}
    </p>
    <button
      v-if="actionLabel"
      type="button"
      class="gp-pressable mt-4 inline-flex items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-3 py-1.5 text-[12px] font-medium text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
      @click="emit('action')"
    >
      {{ actionLabel }}
    </button>
  </div>
</template>
