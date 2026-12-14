<script setup lang="ts">
import { computed, ref } from "vue";
import { Columns2, History, Minus, Plus, Rows3, Undo2 } from "lucide-vue-next";
import type { DiffHunk } from "@/types/ipc";

const props = defineProps<{
  diffText: string;
  hunks?: DiffHunk[];
  truncated?: boolean;
  canStageHunk?: boolean;
  isStagedMode?: boolean;
  canDiscardHunk?: boolean;
  filePath?: string | null;
  busy?: boolean;
}>();

const emit = defineEmits<{
  (e: "stageHunk", patch: string): void;
  (e: "unstageHunk", patch: string): void;
  (e: "discardHunk", patch: string): void;
  (e: "openFileHistory", filePath: string): void;
}>();

const viewMode = ref<"split" | "unified">("split");

interface ParsedLine {
  kind: "meta" | "hunk" | "add" | "del" | "ctx";
  oldNum: number | null;
  newNum: number | null;
  text: string;
  hunkIndex?: number;
}

interface SplitRow {
  kind: "meta" | "hunk" | "code";
  hunkIndex?: number;
  headerText?: string;
  leftNum: number | null;
  leftText: string;
  leftType: "del" | "ctx" | "empty";
  rightNum: number | null;
  rightText: string;
  rightType: "add" | "ctx" | "empty";
}

const unifiedLines = computed<ParsedLine[]>(() => {
  if (!props.diffText) return [];
  const rawLines = props.diffText.split("\n");
  const out: ParsedLine[] = [];
  let oldLn = 0;
  let newLn = 0;
  let hunkIdx = -1;

  for (const line of rawLines) {
    if (line.startsWith("@@ ")) {
      hunkIdx += 1;
      const m = line.match(/@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/);
      if (m) {
        oldLn = Number(m[1]);
        newLn = Number(m[2]);
      }
      out.push({ kind: "hunk", oldNum: null, newNum: null, text: line, hunkIndex: hunkIdx });
    } else if (
      line.startsWith("diff --git ") ||
      line.startsWith("index ") ||
      line.startsWith("--- ") ||
      line.startsWith("+++ ") ||
      line.startsWith("new file ") ||
      line.startsWith("deleted file ")
    ) {
      out.push({ kind: "meta", oldNum: null, newNum: null, text: line });
    } else if (line.startsWith("+")) {
      out.push({ kind: "add", oldNum: null, newNum: newLn++, text: line.slice(1) });
    } else if (line.startsWith("-")) {
      out.push({ kind: "del", oldNum: oldLn++, newNum: null, text: line.slice(1) });
    } else if (line.startsWith(" ")) {
      out.push({ kind: "ctx", oldNum: oldLn++, newNum: newLn++, text: line.slice(1) });
    } else if (line.length > 0) {
      out.push({ kind: "meta", oldNum: null, newNum: null, text: line });
    }
  }
  return out;
});

const splitRows = computed<SplitRow[]>(() => {
  const lines = unifiedLines.value;
  const rows: SplitRow[] = [];
  let i = 0;

  while (i < lines.length) {
    const cur = lines[i];
    if (cur.kind === "meta") {
      rows.push({
        kind: "meta",
        headerText: cur.text,
        leftNum: null,
        leftText: "",
        leftType: "empty",
        rightNum: null,
        rightText: "",
        rightType: "empty",
      });
      i += 1;
    } else if (cur.kind === "hunk") {
      rows.push({
        kind: "hunk",
        hunkIndex: cur.hunkIndex,
        headerText: cur.text,
        leftNum: null,
        leftText: "",
        leftType: "empty",
        rightNum: null,
        rightText: "",
        rightType: "empty",
      });
      i += 1;
    } else if (cur.kind === "ctx") {
      rows.push({
        kind: "code",
        leftNum: cur.oldNum,
        leftText: cur.text,
        leftType: "ctx",
        rightNum: cur.newNum,
        rightText: cur.text,
        rightType: "ctx",
      });
      i += 1;
    } else {
      // Pair consecutive deletions with consecutive additions side-by-side
      const dels: ParsedLine[] = [];
      const adds: ParsedLine[] = [];
      while (i < lines.length && lines[i].kind === "del") {
        dels.push(lines[i]);
        i += 1;
      }
      while (i < lines.length && lines[i].kind === "add") {
        adds.push(lines[i]);
        i += 1;
      }
      const maxLen = Math.max(dels.length, adds.length);
      for (let k = 0; k < maxLen; k++) {
        const d = dels[k];
        const a = adds[k];
        rows.push({
          kind: "code",
          leftNum: d ? d.oldNum : null,
          leftText: d ? d.text : "",
          leftType: d ? "del" : "empty",
          rightNum: a ? a.newNum : null,
          rightText: a ? a.text : "",
          rightType: a ? "add" : "empty",
        });
      }
    }
  }
  return rows;
});

function getHunkPatch(idx?: number): string | null {
  if (idx === undefined || idx < 0 || !props.hunks || !props.hunks[idx]) return null;
  return props.hunks[idx].patch;
}
</script>

<template>
  <div class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)]">
    <!-- Toolbar -->
    <div class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)] bg-[var(--surface-subtle)]/50 px-3 py-1.5 text-[11.5px]">
      <div class="flex min-w-0 items-center gap-2">
        <span v-if="filePath" class="truncate font-mono font-medium text-[var(--text-primary)] selectable">
          {{ filePath }}
        </span>
        <span v-else class="text-[var(--text-muted)]">代码差异预览</span>
        <span
          v-if="truncated"
          class="shrink-0 rounded bg-[var(--accent-amber-bg)] px-1.5 py-0.5 text-[10px] text-[var(--accent-amber)]"
        >
          超过 256 KB 已截断
        </span>
      </div>

      <div class="flex shrink-0 items-center gap-1.5">
        <button
          v-if="filePath"
          type="button"
          class="gp-pressable inline-flex h-6 items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
          @click="emit('openFileHistory', filePath)"
        >
          <History class="h-3 w-3" /> 文件历史
        </button>

        <div class="inline-flex rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] p-0.5">
          <button
            type="button"
            class="inline-flex items-center gap-1 rounded px-2 py-0.5 text-[11px]"
            :class="viewMode === 'split' ? 'bg-[var(--surface-active)] font-medium text-[var(--text-primary)]' : 'text-[var(--text-muted)]'"
            @click="viewMode = 'split'"
          >
            <Columns2 class="h-3 w-3" /> 左右分栏
          </button>
          <button
            type="button"
            class="inline-flex items-center gap-1 rounded px-2 py-0.5 text-[11px]"
            :class="viewMode === 'unified' ? 'bg-[var(--surface-active)] font-medium text-[var(--text-primary)]' : 'text-[var(--text-muted)]'"
            @click="viewMode = 'unified'"
          >
            <Rows3 class="h-3 w-3" /> 统一视图
          </button>
        </div>
      </div>
    </div>

    <!-- Empty -->
    <div
      v-if="!diffText.trim()"
      class="flex flex-1 items-center justify-center py-10 text-[12px] text-[var(--text-muted)]"
    >
      暂无文本差异（可能是二进制文件或内容完全一致）
    </div>

    <!-- Split View -->
    <div v-else-if="viewMode === 'split'" class="gp-scroll min-h-0 flex-1 font-mono text-[11.5px] leading-[1.55] selectable">
      <div class="min-w-[680px]">
        <template v-for="(row, idx) in splitRows" :key="idx">
          <div
            v-if="row.kind === 'meta'"
            class="border-b border-[var(--border-subtle)]/40 bg-[var(--surface-subtle)]/40 px-3 py-0.5 text-[10.5px] text-[var(--text-muted)]"
          >
            {{ row.headerText }}
          </div>

          <div
            v-else-if="row.kind === 'hunk'"
            class="flex items-center justify-between gap-2 border-y border-[var(--border-subtle)]/60 bg-[var(--accent-cobalt-bg)]/35 px-3 py-1 text-[11px] text-[var(--accent-cobalt)]"
          >
            <span class="truncate">{{ row.headerText }}</span>
            <div v-if="getHunkPatch(row.hunkIndex)" class="flex shrink-0 items-center gap-1">
              <button
                v-if="canStageHunk && !isStagedMode"
                type="button"
                class="inline-flex items-center gap-0.5 rounded bg-[var(--accent-pulse)] px-1.5 py-0.5 font-sans text-[10.5px] font-medium text-white hover:opacity-90 disabled:opacity-45"
                :disabled="busy"
                @click="emit('stageHunk', getHunkPatch(row.hunkIndex)!)"
              >
                <Plus class="h-2.5 w-2.5" /> 暂存此块
              </button>
              <button
                v-if="canStageHunk && isStagedMode"
                type="button"
                class="inline-flex items-center gap-0.5 rounded border border-[var(--border-strong)] bg-[var(--surface-card)] px-1.5 py-0.5 font-sans text-[10.5px] text-[var(--text-primary)] hover:bg-[var(--surface-hover)] disabled:opacity-45"
                :disabled="busy"
                @click="emit('unstageHunk', getHunkPatch(row.hunkIndex)!)"
              >
                <Minus class="h-2.5 w-2.5" /> 取消暂存此块
              </button>
              <button
                v-if="canDiscardHunk && !isStagedMode"
                type="button"
                class="inline-flex items-center gap-0.5 rounded bg-[var(--accent-crimson)] px-1.5 py-0.5 font-sans text-[10.5px] font-medium text-white hover:opacity-90 disabled:opacity-45"
                :disabled="busy"
                title="执行前自动创建安全快照"
                @click="emit('discardHunk', getHunkPatch(row.hunkIndex)!)"
              >
                <Undo2 class="h-2.5 w-2.5" /> 撤销此块
              </button>
            </div>
          </div>

          <div v-else class="grid grid-cols-2 divide-x divide-[var(--border-subtle)]/50">
            <!-- Left (Old) -->
            <div
              class="flex min-w-0"
              :class="
                row.leftType === 'del'
                  ? 'bg-[var(--accent-crimson-bg)]/45 text-[var(--accent-crimson)]'
                  : row.leftType === 'empty'
                    ? 'bg-[var(--surface-subtle)]/25'
                    : 'text-[var(--text-secondary)]'
              "
            >
              <span class="w-10 shrink-0 select-none border-r border-[var(--border-subtle)]/30 pr-2 text-right text-[10.5px] tabular-nums text-[var(--text-muted)]">
                {{ row.leftNum ?? "" }}
              </span>
              <span class="min-w-0 flex-1 whitespace-pre-wrap break-all px-2">{{ row.leftText || " " }}</span>
            </div>

            <!-- Right (New) -->
            <div
              class="flex min-w-0"
              :class="
                row.rightType === 'add'
                  ? 'bg-[var(--accent-pulse-bg)]/45 text-[var(--accent-pulse)]'
                  : row.rightType === 'empty'
                    ? 'bg-[var(--surface-subtle)]/25'
                    : 'text-[var(--text-secondary)]'
              "
            >
              <span class="w-10 shrink-0 select-none border-r border-[var(--border-subtle)]/30 pr-2 text-right text-[10.5px] tabular-nums text-[var(--text-muted)]">
                {{ row.rightNum ?? "" }}
              </span>
              <span class="min-w-0 flex-1 whitespace-pre-wrap break-all px-2">{{ row.rightText || " " }}</span>
            </div>
          </div>
        </template>
      </div>
    </div>

    <!-- Unified View -->
    <div v-else class="gp-scroll min-h-0 flex-1 font-mono text-[11.5px] leading-[1.55] selectable">
      <template v-for="(line, idx) in unifiedLines" :key="idx">
        <div
          v-if="line.kind === 'meta'"
          class="bg-[var(--surface-subtle)]/40 px-3 py-0.5 text-[10.5px] text-[var(--text-muted)]"
        >
          {{ line.text }}
        </div>
        <div
          v-else-if="line.kind === 'hunk'"
          class="flex items-center justify-between gap-2 border-y border-[var(--border-subtle)]/60 bg-[var(--accent-cobalt-bg)]/35 px-3 py-1 text-[11px] text-[var(--accent-cobalt)]"
        >
          <span class="truncate">{{ line.text }}</span>
          <div v-if="getHunkPatch(line.hunkIndex)" class="flex shrink-0 items-center gap-1">
            <button
              v-if="canStageHunk && !isStagedMode"
              type="button"
              class="inline-flex items-center gap-0.5 rounded bg-[var(--accent-pulse)] px-1.5 py-0.5 font-sans text-[10.5px] font-medium text-white"
              :disabled="busy"
              @click="emit('stageHunk', getHunkPatch(line.hunkIndex)!)"
            >
              <Plus class="h-2.5 w-2.5" /> 暂存此块
            </button>
            <button
              v-if="canStageHunk && isStagedMode"
              type="button"
              class="inline-flex items-center gap-0.5 rounded border border-[var(--border-strong)] bg-[var(--surface-card)] px-1.5 py-0.5 font-sans text-[10.5px] text-[var(--text-primary)]"
              :disabled="busy"
              @click="emit('unstageHunk', getHunkPatch(line.hunkIndex)!)"
            >
              <Minus class="h-2.5 w-2.5" /> 取消暂存此块
            </button>
            <button
              v-if="canDiscardHunk && !isStagedMode"
              type="button"
              class="inline-flex items-center gap-0.5 rounded bg-[var(--accent-crimson)] px-1.5 py-0.5 font-sans text-[10.5px] font-medium text-white"
              :disabled="busy"
              @click="emit('discardHunk', getHunkPatch(line.hunkIndex)!)"
            >
              <Undo2 class="h-2.5 w-2.5" /> 撤销此块
            </button>
          </div>
        </div>
        <div
          v-else
          class="flex min-w-0"
          :class="
            line.kind === 'add'
              ? 'bg-[var(--accent-pulse-bg)]/45 text-[var(--accent-pulse)]'
              : line.kind === 'del'
                ? 'bg-[var(--accent-crimson-bg)]/45 text-[var(--accent-crimson)]'
                : 'text-[var(--text-secondary)]'
          "
        >
          <span class="w-10 shrink-0 select-none pr-2 text-right text-[10.5px] tabular-nums text-[var(--text-muted)]">
            {{ line.oldNum ?? "" }}
          </span>
          <span class="w-10 shrink-0 select-none border-r border-[var(--border-subtle)]/30 pr-2 text-right text-[10.5px] tabular-nums text-[var(--text-muted)]">
            {{ line.newNum ?? "" }}
          </span>
          <span class="w-4 shrink-0 select-none text-center">
            {{ line.kind === 'add' ? '+' : line.kind === 'del' ? '-' : ' ' }}
          </span>
          <span class="min-w-0 flex-1 whitespace-pre-wrap break-all pr-3">{{ line.text || " " }}</span>
        </div>
      </template>
    </div>
  </div>
</template>
