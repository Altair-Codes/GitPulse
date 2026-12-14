<script setup lang="ts">
import { computed } from "vue";
import { resolveRuleColorVar } from "@/composables/useCommitConventions";
import { useAppStore } from "@/stores/app";

const props = withDefaults(
  defineProps<{
    subject: string;
    truncate?: boolean;
  }>(),
  {
    truncate: true,
  }
);

const appStore = useAppStore();

interface ParsedConventional {
  kind: "conventional";
  type: string;
  scope: string | null;
  breaking: boolean;
  body: string;
  colorVar: string;
}

interface ParsedMerge {
  kind: "merge";
  label: string;
  source: string | null;
  connector: string | null;
  target: string | null;
  rest: string;
  colorVar: string;
}

interface ParsedPlain {
  kind: "plain";
  text: string;
}

type ParsedSubject = ParsedConventional | ParsedMerge | ParsedPlain;

const GENERIC_PREFIX_RE =
  /^([a-zA-Z][a-zA-Z0-9_-]{1,20})(?:\(([^)\n]{1,42})\))?(!)?:\s*(.*)$/;

const BUILTIN_TYPES = new Set([
  "feat",
  "fix",
  "refactor",
  "perf",
  "docs",
  "style",
  "test",
  "chore",
  "ci",
  "build",
  "revert",
]);

const MERGE_BRANCH_RE =
  /^Merge\s+((?:remote-tracking\s+)?branch|pull request|tag)\s+('[^']+'|[^\s]+)(?:\s+(into|of)\s+(.+))?$/i;

function resolveTypeColorVar(rawType: string): string {
  const lower = rawType.toLowerCase();
  const customRule = appStore.settings.commitConventions?.find(
    (r) => r.enabled && r.prefix.toLowerCase() === lower
  );
  if (customRule) {
    return resolveRuleColorVar(customRule);
  }
  switch (lower) {
    case "feat":
      return "var(--gp-color-commit-feat)";
    case "fix":
    case "revert":
      return "var(--gp-color-commit-fix)";
    case "refactor":
      return "var(--gp-color-commit-refactor)";
    case "perf":
      return "var(--gp-color-commit-perf)";
    case "docs":
      return "var(--gp-color-commit-docs)";
    case "style":
      return "var(--gp-color-commit-style)";
    case "test":
      return "var(--gp-color-commit-test)";
    case "chore":
    case "ci":
    case "build":
      return "var(--gp-color-commit-chore)";
    default:
      return "var(--text-secondary)";
  }
}

const parsed = computed<ParsedSubject>(() => {
  const raw = props.subject ?? "";
  if (!appStore.settings.colorScheme?.commitConventionEnabled) {
    return { kind: "plain", text: raw };
  }

  const m = raw.match(GENERIC_PREFIX_RE);
  if (m) {
    const rawType = m[1];
    const lower = rawType.toLowerCase();
    const isCustomDefined = Boolean(
      appStore.settings.commitConventions?.some(
        (r) => r.enabled && r.prefix.toLowerCase() === lower
      )
    );
    if (BUILTIN_TYPES.has(lower) || isCustomDefined) {
      return {
        kind: "conventional",
        type: lower,
        scope: m[2] || null,
        breaking: Boolean(m[3]),
        body: m[4] || "",
        colorVar: resolveTypeColorVar(rawType),
      };
    }
  }

  const mm = raw.match(MERGE_BRANCH_RE);
  if (mm) {
    return {
      kind: "merge",
      label: "Merge",
      source: mm[2] || null,
      connector: mm[3] || null,
      target: mm[4] || null,
      rest: mm[1] || "branch",
      colorVar: "var(--gp-color-commit-merge)",
    };
  }

  if (/^Merge\s+/i.test(raw)) {
    return {
      kind: "merge",
      label: "Merge",
      source: null,
      connector: null,
      target: null,
      rest: raw.replace(/^Merge\s+/i, ""),
      colorVar: "var(--gp-color-commit-merge)",
    };
  }

  return { kind: "plain", text: raw };
});

function badgeStyle(colorVar: string): Record<string, string> {
  return {
    color: colorVar,
    backgroundColor: `color-mix(in srgb, ${colorVar} 14%, transparent)`,
    borderColor: `color-mix(in srgb, ${colorVar} 30%, transparent)`,
  };
}
</script>

<template>
  <span
    class="inline-flex max-w-full items-baseline gap-1.5"
    :class="truncate ? 'min-w-0 overflow-hidden' : 'flex-wrap'"
    :title="subject"
  >
    <template v-if="parsed.kind === 'conventional'">
      <span
        class="inline-flex shrink-0 items-center rounded border px-1.5 py-0 font-mono text-[10.5px] font-semibold leading-[1.45]"
        :style="badgeStyle(parsed.colorVar)"
      >
        {{ parsed.type }}<span v-if="parsed.scope" class="ml-0.5 font-normal opacity-80">({{ parsed.scope }})</span><span v-if="parsed.breaking" class="ml-0.5 font-bold">!</span>
      </span>
      <span :class="truncate ? 'min-w-0 truncate' : ''">{{ parsed.body }}</span>
    </template>

    <template v-else-if="parsed.kind === 'merge'">
      <span
        class="inline-flex shrink-0 items-center rounded border px-1.5 py-0 font-mono text-[10.5px] font-semibold leading-[1.45]"
        :style="badgeStyle(parsed.colorVar)"
      >
        {{ parsed.label }}
      </span>
      <span :class="truncate ? 'min-w-0 truncate' : ''">
        <template v-if="parsed.source">
          <span class="opacity-75">{{ parsed.rest }}</span>
          <span class="mx-1 font-mono font-medium" style="color: var(--gp-color-branch-local)">
            {{ parsed.source }}
          </span>
          <template v-if="parsed.target">
            <span class="opacity-75">{{ parsed.connector }}</span>
            <span class="ml-1 font-mono font-medium" style="color: var(--gp-color-branch-current)">
              {{ parsed.target }}
            </span>
          </template>
        </template>
        <template v-else>{{ parsed.rest }}</template>
      </span>
    </template>

    <span v-else :class="truncate ? 'min-w-0 truncate' : ''">{{ parsed.text }}</span>
  </span>
</template>
