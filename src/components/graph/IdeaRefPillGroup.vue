<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import type { CommitRefBadge } from "@/types/ipc";

const props = defineProps<{
  refs: CommitRefBadge[];
  compact?: boolean;
  wrap?: boolean;
  maxPills?: number;
  /** 自适应父容器宽度：空间不足时胶囊内部的分支名以省略号截断，而不是被容器硬裁切 */
  fit?: boolean;
}>();

export interface MergedIdeaPill {
  key: string;
  kind: "merged" | "head" | "local" | "remote" | "tag";
  remotePrefix?: string;
  branchName: string;
  label: string;
  isCurrent: boolean;
}

const pills = computed<MergedIdeaPill[]>(() => {
  const out: MergedIdeaPill[] = [];
  const locals = props.refs.filter((r) => r.kind === "head" || r.kind === "local");
  const remotes = props.refs.filter((r) => r.kind === "remote");
  const tags = props.refs.filter((r) => r.kind === "tag");
  const usedRemotes = new Set<string>();

  // Put current HEAD branch first so it always stands out on the left
  const sortedLocals = [...locals].sort((a, b) => Number(b.isCurrent) - Number(a.isCurrent));

  for (const loc of sortedLocals) {
    const matchedRemote = remotes.find(
      (rem) => !usedRemotes.has(rem.name) && rem.shortName === loc.shortName
    );
    if (matchedRemote) {
      usedRemotes.add(matchedRemote.name);
      const remotePrefix = matchedRemote.name.includes("/")
        ? matchedRemote.name.split("/")[0]
        : "origin";
      out.push({
        key: `merged-${matchedRemote.name}-${loc.name}`,
        kind: "merged",
        remotePrefix,
        branchName: loc.shortName,
        label: `${remotePrefix} & ${loc.shortName}`,
        isCurrent: loc.isCurrent,
      });
    } else {
      out.push({
        key: `${loc.kind}-${loc.name}`,
        kind: loc.kind === "head" ? "head" : "local",
        branchName: loc.shortName,
        label: loc.shortName,
        isCurrent: loc.isCurrent,
      });
    }
  }

  for (const rem of remotes) {
    if (usedRemotes.has(rem.name)) continue;
    out.push({
      key: `remote-${rem.name}`,
      kind: "remote",
      branchName: rem.name,
      label: rem.name,
      isCurrent: false,
    });
  }

  for (const t of tags) {
    out.push({
      key: `tag-${t.name}`,
      kind: "tag",
      branchName: t.name,
      label: t.name,
      isCurrent: false,
    });
  }

  return out;
});

const visiblePills = computed(() => {
  if (props.maxPills && props.maxPills > 0 && pills.value.length > props.maxPills) {
    return pills.value.slice(0, props.maxPills);
  }
  return pills.value;
});

const overflowPills = computed(() => {
  if (props.maxPills && props.maxPills > 0 && pills.value.length > props.maxPills) {
    return pills.value.slice(props.maxPills);
  }
  return [];
});

const fitRef = ref<HTMLElement | null>(null);
const wrappedCount = ref(0);
let fitObserver: ResizeObserver | null = null;
let measureRaf: number | null = null;

function measureWrappedPills() {
  if (!props.fit || !fitRef.value) {
    wrappedCount.value = 0;
    return;
  }
  const children = Array.from(fitRef.value.children) as HTMLElement[];
  if (children.length === 0) {
    wrappedCount.value = 0;
    return;
  }
  const firstTop = children[0].offsetTop;
  let hidden = 0;
  for (let i = 1; i < children.length; i++) {
    if (children[i].offsetTop > firstTop + 2) {
      hidden++;
    }
  }
  wrappedCount.value = hidden;
}

function scheduleMeasure() {
  if (measureRaf !== null) {
    cancelAnimationFrame(measureRaf);
  }
  measureRaf = requestAnimationFrame(() => {
    measureRaf = null;
    measureWrappedPills();
  });
}

watch(
  [() => props.fit, fitRef, visiblePills],
  ([isFit, el]) => {
    fitObserver?.disconnect();
    fitObserver = null;
    if (!isFit || !el) {
      wrappedCount.value = 0;
      return;
    }
    if (typeof ResizeObserver !== "undefined") {
      fitObserver = new ResizeObserver(scheduleMeasure);
      fitObserver.observe(el);
    }
    scheduleMeasure();
  },
  { flush: "post", immediate: true }
);

onBeforeUnmount(() => {
  fitObserver?.disconnect();
  fitObserver = null;
  if (measureRaf !== null) {
    cancelAnimationFrame(measureRaf);
    measureRaf = null;
  }
});

const wrappedHiddenPills = computed(() => {
  if (!props.fit || wrappedCount.value <= 0) return [];
  const start = Math.max(0, visiblePills.value.length - wrappedCount.value);
  return visiblePills.value.slice(start);
});

const hiddenPills = computed(() => [
  ...wrappedHiddenPills.value,
  ...overflowPills.value,
]);

function accentVar(pill: MergedIdeaPill): string {
  if (pill.isCurrent || pill.kind === "head") return "var(--gp-color-branch-current)";
  if (pill.kind === "merged" || pill.kind === "local") return "var(--gp-color-branch-local)";
  if (pill.kind === "remote") return "var(--gp-color-branch-remote)";
  return "var(--accent-cobalt)";
}

function capsuleStyle(pill: MergedIdeaPill): Record<string, string> {
  const accent = accentVar(pill);
  return {
    backgroundColor: `color-mix(in srgb, ${accent} ${pill.isCurrent ? "13%" : "10%"}, transparent)`,
    borderColor: `color-mix(in srgb, ${accent} ${pill.isCurrent ? "38%" : "28%"}, transparent)`,
    color: accent,
  };
}
</script>

<template>
  <div
    v-if="visiblePills.length > 0"
    class="inline-flex max-w-full min-w-0 items-center font-mono"
    :class="[
      compact ? 'gap-1 text-[10px]' : 'gap-1.5 text-[11px]',
      wrap ? 'flex-wrap' : fit ? 'whitespace-nowrap' : 'shrink-0 whitespace-nowrap',
    ]"
    :style="fit ? { '--gp-pill-h': compact ? '18px' : '20px' } : undefined"
    :title="fit ? `分支：${pills.map((p) => p.label).join(' | ')}` : undefined"
  >
    <div
      :ref="fit ? (el) => (fitRef = el as HTMLElement | null) : undefined"
      :class="
        fit
          ? ['gp-pill-fit min-w-0', compact ? 'gap-x-1' : 'gap-x-1.5']
          : 'contents'
      "
    >
      <span
        v-for="pill in visiblePills"
        :key="pill.key"
        class="box-border inline-flex items-center gap-1 whitespace-nowrap rounded-full border leading-none transition-colors"
        :class="[
          compact ? 'h-[18px] px-1.5' : 'h-5 px-2',
          pill.isCurrent ? 'font-semibold' : 'font-medium',
          fit ? 'min-w-0' : 'shrink-0',
        ]"
        :style="capsuleStyle(pill)"
        :title="
          pill.kind === 'merged'
            ? `本地分支与远端已同步：${pill.label}`
            : pill.kind === 'head'
              ? `当前检出分支：${pill.label}`
              : pill.kind === 'tag'
                ? `版本标签：${pill.label}`
                : pill.label
        "
      >
        <!-- Dual stacked IDEA tag icon for synced local + remote (origin & develop_sq) -->
        <svg
          v-if="pill.kind === 'merged'"
          :class="compact ? 'h-2.5 w-3.5' : 'h-3 w-4'"
          class="shrink-0"
          viewBox="0 0 18 14"
          fill="none"
        >
          <path
            d="M2.5 7L6.5 2.5H12.5V11.5H6.5L2.5 7Z"
            style="stroke: var(--gp-color-branch-remote)"
            stroke-width="1.45"
            stroke-linejoin="round"
          />
          <path
            d="M6.2 7L10.2 2.5H16.2V11.5H10.2L6.2 7Z"
            fill="var(--surface-card)"
            :style="{
              stroke: pill.isCurrent
                ? 'var(--gp-color-branch-current)'
                : 'var(--gp-color-branch-local)',
            }"
            stroke-width="1.45"
            stroke-linejoin="round"
          />
          <circle
            cx="13"
            cy="7"
            r="1.2"
            :style="{
              fill: pill.isCurrent
                ? 'var(--gp-color-branch-current)'
                : 'var(--gp-color-branch-local)',
            }"
          />
        </svg>

        <!-- Single tag icon for standalone local / head / remote / tag -->
        <svg
          v-else
          :class="compact ? 'h-2.5 w-2.5' : 'h-3 w-3'"
          class="shrink-0"
          viewBox="0 0 14 14"
          fill="none"
        >
          <path
            d="M2 7L6 2.5H12.2V11.5H6L2 7Z"
            :style="{ stroke: accentVar(pill) }"
            stroke-width="1.45"
            stroke-linejoin="round"
          />
          <circle cx="9.2" cy="7" r="1.2" :style="{ fill: accentVar(pill) }" />
        </svg>

        <template v-if="pill.kind === 'merged'">
          <span style="color: var(--gp-color-branch-remote)" class="shrink-0 leading-none opacity-90">{{ pill.remotePrefix }}</span>
          <span class="shrink-0 leading-none opacity-55">&amp;</span>
          <span class="min-w-0 max-w-[116px] truncate leading-none">{{ pill.branchName }}</span>
        </template>
        <span v-else class="min-w-0 max-w-[132px] truncate leading-none">{{ pill.label }}</span>
      </span>
    </div>

    <span
      v-if="hiddenPills.length > 0"
      class="box-border inline-flex shrink-0 items-center rounded-full border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-1.5 leading-none tabular-nums text-[9.5px] text-[var(--text-muted)]"
      :class="compact ? 'h-[18px]' : 'h-5'"
      :title="`更多分支：${hiddenPills.map((p) => p.label).join(' | ')}`"
    >
      +{{ hiddenPills.length }}
    </span>
  </div>
</template>

<style scoped>
/*
 * fit 模式：单行限高 + 换行隐藏。
 * 首个胶囊（当前分支）独占一行时可收缩并以省略号截断；
 * 后续胶囊放不下完整宽度时整体换到被裁掉的第二行，不会出现半截胶囊；
 * 「+N」位于容器外部，始终可见并计入被隐藏分支数量。
 */
.gp-pill-fit {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  align-content: flex-start;
  height: calc(var(--gp-pill-h) + 2px);
  padding-block: 1px;
  row-gap: 8px;
  overflow: hidden;
  box-sizing: border-box;
}
</style>
