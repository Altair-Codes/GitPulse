<script setup lang="ts">
import { computed } from "vue";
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
    class="inline-flex max-w-full items-center font-mono"
    :class="[
      compact ? 'gap-1 text-[10px]' : 'gap-1.5 text-[11px]',
      wrap ? 'flex-wrap' : fit ? 'gp-pill-fit min-w-0 whitespace-nowrap' : 'shrink-0 whitespace-nowrap',
    ]"
    :title="fit ? `分支：${pills.map((p) => p.label).join(' | ')}` : undefined"
  >
    <span
      v-for="pill in visiblePills"
      :key="pill.key"
      class="inline-flex items-center gap-1 whitespace-nowrap rounded-full border leading-tight transition-colors"
      :class="[
        compact ? 'px-1.5 py-[2px]' : 'px-2 py-[2.5px]',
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
        <span style="color: var(--gp-color-branch-remote)" class="shrink-0 opacity-90">{{ pill.remotePrefix }}</span>
        <span class="shrink-0 opacity-55">&amp;</span>
        <span class="min-w-0 max-w-[116px] truncate">{{ pill.branchName }}</span>
      </template>
      <span v-else class="min-w-0 max-w-[132px] truncate">{{ pill.label }}</span>
    </span>

    <span
      v-if="overflowPills.length > 0"
      class="inline-flex shrink-0 items-center rounded-full border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-1.5 py-[2px] tabular-nums text-[9.5px] text-[var(--text-muted)]"
      :title="`更多分支：${overflowPills.map((p) => p.label).join(' | ')}`"
    >
      +{{ overflowPills.length }}
    </span>
  </div>
</template>

<style scoped>
/*
 * fit 模式：单行限高 + 换行隐藏。
 * 首个胶囊（当前分支）独占一行时可收缩并以省略号截断；
 * 后续胶囊放不下完整宽度时整体换到被裁掉的第二行，不会出现半截胶囊。
 */
.gp-pill-fit {
  flex-wrap: wrap;
  align-content: flex-start;
  height: 1.25rem;
  row-gap: 1rem;
  overflow: hidden;
}
</style>
