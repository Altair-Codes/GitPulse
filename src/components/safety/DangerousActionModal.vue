<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { AlertTriangle, ShieldCheck, X } from "lucide-vue-next";

const props = defineProps<{
  open: boolean;
  title: string;
  description: string;
  confirmLabel?: string;
  autoSnapshotNotice?: string | null;
  requiredBranchName?: string | null;
  dangerLevel?: "warning" | "danger";
}>();

const emit = defineEmits<{
  (e: "cancel"): void;
  (e: "confirm", typedBranchName: string | null): void;
}>();

const typedName = ref("");

watch(
  () => props.open,
  (isOpen) => {
    if (isOpen) {
      typedName.value = "";
    }
  }
);

const canConfirm = computed(() => {
  if (!props.requiredBranchName) return true;
  return typedName.value.trim() === props.requiredBranchName.trim();
});

function handleConfirm() {
  if (!canConfirm.value) return;
  emit("confirm", props.requiredBranchName ? typedName.value.trim() : null);
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-xs"
      @click.self="emit('cancel')"
    >
      <div class="w-full max-w-[480px] overflow-hidden rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-card)] shadow-[var(--shadow-popover)]">
        <div class="flex items-center justify-between border-b border-[var(--border-subtle)] px-4 py-3">
          <div class="flex items-center gap-2">
            <AlertTriangle
              class="h-4 w-4"
              :class="dangerLevel === 'danger' ? 'text-[var(--accent-crimson)]' : 'text-[var(--accent-amber)]'"
            />
            <h3 class="text-[13.5px] font-semibold text-[var(--text-primary)]">{{ title }}</h3>
          </div>
          <button
            type="button"
            class="gp-pressable rounded-[var(--radius-item)] p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)]"
            @click="emit('cancel')"
          >
            <X class="h-4 w-4" />
          </button>
        </div>

        <div class="space-y-3 p-4 text-[12.5px]">
          <p class="leading-relaxed text-[var(--text-secondary)]">{{ description }}</p>

          <div
            v-if="autoSnapshotNotice"
            class="flex items-start gap-2 rounded-[var(--radius-item)] border border-[var(--accent-pulse)]/35 bg-[var(--accent-pulse-bg)]/40 px-3 py-2 text-[11.5px] text-[var(--accent-pulse)]"
          >
            <ShieldCheck class="mt-0.5 h-3.5 w-3.5 shrink-0" />
            <span>{{ autoSnapshotNotice }}</span>
          </div>

          <div v-if="requiredBranchName" class="space-y-1.5">
            <label class="block text-[11.5px] font-medium text-[var(--accent-crimson)]">
              该目标匹配受保护分支或高危操作，请输入分支名 <code class="font-mono font-semibold">{{ requiredBranchName }}</code> 确认：
            </label>
            <input
              v-model="typedName"
              type="text"
              :placeholder="requiredBranchName"
              class="h-8 w-full rounded-[var(--radius-item)] border border-[var(--border-strong)] bg-[var(--surface-subtle)] px-2.5 font-mono text-[12px] text-[var(--text-primary)] focus:border-[var(--accent-crimson)] focus:outline-none"
              @keydown.enter="handleConfirm"
            />
          </div>
        </div>

        <div class="flex items-center justify-end gap-2 border-t border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 px-4 py-2.5">
          <button
            type="button"
            class="gp-pressable h-8 rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-3 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
            @click="emit('cancel')"
          >
            取消
          </button>
          <button
            type="button"
            class="gp-pressable h-8 rounded-[var(--radius-item)] px-3.5 text-[12px] font-medium text-white disabled:opacity-45"
            :class="dangerLevel === 'danger' ? 'bg-[var(--accent-crimson)]' : 'bg-[var(--accent-amber)]'"
            :disabled="!canConfirm"
            @click="handleConfirm"
          >
            {{ confirmLabel || "确认执行" }}
          </button>
        </div>
      </div>
    </div>
  </Teleport>
</template>
