<script setup lang="ts">
import { computed } from "vue";
import type { CommitRefBadge } from "@/types/ipc";

const props = defineProps<{
  refs: CommitRefBadge[];
  compact?: boolean;
  wrap?: boolean;
}>();

export interface MergedIdeaPill {
  key: string;
  kind: "merged" | "head" | "local" | "remote" | "tag";
  label: string;
  branchName: string;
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
        label: `${remotePrefix} & ${loc.shortName}`,
        branchName: loc.shortName,
        isCurrent: loc.isCurrent,
      });
    } else {
      out.push({
        key: `${loc.kind}-${loc.name}`,
        kind: loc.kind === "head" ? "head" : "local",
        label: loc.shortName,
        branchName: loc.shortName,
        isCurrent: loc.isCurrent,
      });
    }
  }

  for (const rem of remotes) {
    if (usedRemotes.has(rem.name)) continue;
    out.push({
      key: `remote-${rem.name}`,
      kind: "remote",
      label: rem.name,
      branchName: rem.name,
      isCurrent: false,
    });
  }

  for (const t of tags) {
    out.push({
      key: `tag-${t.name}`,
      kind: "tag",
      label: t.name,
      branchName: t.name,
      isCurrent: false,
    });
  }

  return out;
});
</script>

<template>
  <div
    v-if="pills.length > 0"
    class="inline-flex max-w-full items-center rounded-[6px] border border-[var(--border-subtle)]/90 bg-[var(--surface-subtle)]/75 px-1.5 py-0.5 font-mono"
    :class="[
      compact ? 'gap-1 text-[10px]' : 'gap-1.5 text-[11px]',
      wrap ? 'flex-wrap' : 'shrink-0 whitespace-nowrap',
    ]"
  >
    <template v-for="(pill, idx) in pills" :key="pill.key">
      <span
        v-if="idx > 0"
        class="mx-0.5 select-none text-[var(--border-strong)]"
        aria-hidden="true"
      >
        |
      </span>
      <span
        class="inline-flex shrink-0 items-center gap-1 whitespace-nowrap"
        :class="
          pill.isCurrent
            ? 'font-semibold text-[var(--text-primary)]'
            : pill.kind === 'tag'
              ? 'text-[var(--accent-cobalt)]'
              : 'text-[var(--text-secondary)]'
        "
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
        <!-- Dual stacked IDEA tag icon for merged local + remote (origin & develop_sq) -->
        <svg
          v-if="pill.kind === 'merged'"
          :class="compact ? 'h-3 w-3.5' : 'h-3.5 w-4'"
          class="shrink-0"
          viewBox="0 0 18 14"
          fill="none"
        >
          <path
            d="M2.5 7L6.5 2.5H12.5V11.5H6.5L2.5 7Z"
            stroke="#8b5cf6"
            stroke-width="1.35"
            stroke-linejoin="round"
          />
          <path
            d="M6.2 7L10.2 2.5H16.2V11.5H10.2L6.2 7Z"
            fill="var(--surface-card)"
            :stroke="pill.isCurrent ? '#eab308' : '#10b981'"
            stroke-width="1.35"
            stroke-linejoin="round"
          />
          <circle cx="13" cy="7" r="1.15" :fill="pill.isCurrent ? '#eab308' : '#10b981'" />
        </svg>

        <!-- Single tag icon for local / head / remote / tag -->
        <svg
          v-else
          :class="compact ? 'h-3 w-3' : 'h-3.5 w-3.5'"
          class="shrink-0"
          viewBox="0 0 14 14"
          fill="none"
        >
          <path
            d="M2 7L6 2.5H12.2V11.5H6L2 7Z"
            :stroke="
              pill.kind === 'head'
                ? '#eab308'
                : pill.kind === 'local'
                  ? '#10b981'
                  : pill.kind === 'remote'
                    ? '#8b5cf6'
                    : '#0ea5e9'
            "
            stroke-width="1.35"
            stroke-linejoin="round"
          />
          <circle
            cx="9.2"
            cy="7"
            r="1.15"
            :fill="
              pill.kind === 'head'
                ? '#eab308'
                : pill.kind === 'local'
                  ? '#10b981'
                  : pill.kind === 'remote'
                    ? '#8b5cf6'
                    : '#0ea5e9'
            "
          />
        </svg>

        <span>{{ pill.label }}</span>
      </span>
    </template>
  </div>
</template>
