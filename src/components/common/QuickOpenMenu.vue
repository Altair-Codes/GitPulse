<script setup lang="ts">
import { computed } from "vue";
import {
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuPortal,
  DropdownMenuRoot,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "reka-ui";
import { Code2, ExternalLink, FolderOpen, Sparkles, Terminal } from "lucide-vue-next";
import { systemApi } from "@/api/system";
import { useAppStore } from "@/stores/app";
import { pushToast } from "@/composables/useToast";

const props = defineProps<{
  repoPath: string;
  compact?: boolean;
}>();

const appStore = useAppStore();

const availableTools = computed(() =>
  appStore.externalTools.filter((t) => t.available)
);

const fileManagers = computed(() =>
  availableTools.value.filter((t) => t.kind === "file_manager")
);
const terminals = computed(() =>
  availableTools.value.filter((t) => t.kind === "terminal")
);
const ides = computed(() => availableTools.value.filter((t) => t.kind === "ide"));
const aiClis = computed(() =>
  availableTools.value.filter((t) => t.kind === "ai_cli")
);

async function handleOpen(toolId: string, customCmd?: string) {
  try {
    await systemApi.openInExternalTool(props.repoPath, toolId, customCmd);
  } catch (err) {
    pushToast("打开外部工具失败", "error", String(err));
  }
}
</script>

<template>
  <DropdownMenuRoot>
    <DropdownMenuTrigger as-child>
      <button
        type="button"
        class="gp-pressable inline-flex items-center rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] text-[12px] font-medium text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
        :class="compact ? 'h-7 w-7 justify-center p-0' : 'h-7 gap-1.5 px-2.5'"
        title="在外部工具中打开"
        @click.stop
      >
        <ExternalLink class="h-3.5 w-3.5" />
        <span v-if="!compact">打开</span>
      </button>
    </DropdownMenuTrigger>

    <DropdownMenuPortal>
      <DropdownMenuContent
        align="end"
        :side-offset="6"
        class="z-50 min-w-[200px] rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-elevated)] p-1 text-[12px] shadow-[var(--shadow-popover)]"
      >
        <DropdownMenuLabel class="px-2 py-1 text-[11px] font-medium text-[var(--text-muted)]">
          目录与终端
        </DropdownMenuLabel>
        <DropdownMenuItem
          v-for="tool in fileManagers"
          :key="tool.id"
          class="flex cursor-pointer items-center gap-2 rounded-[var(--radius-item)] px-2 py-1.5 text-[var(--text-primary)] outline-none data-[highlighted]:bg-[var(--surface-hover)]"
          @select="handleOpen(tool.id)"
        >
          <FolderOpen class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
          <span>{{ tool.name }}</span>
        </DropdownMenuItem>
        <DropdownMenuItem
          v-for="tool in terminals"
          :key="tool.id"
          class="flex cursor-pointer items-center gap-2 rounded-[var(--radius-item)] px-2 py-1.5 text-[var(--text-primary)] outline-none data-[highlighted]:bg-[var(--surface-hover)]"
          @select="handleOpen(tool.id)"
        >
          <Terminal class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
          <span>{{ tool.name }}</span>
        </DropdownMenuItem>

        <template v-if="ides.length > 0">
          <DropdownMenuSeparator class="my-1 h-px bg-[var(--border-subtle)]" />
          <DropdownMenuLabel class="px-2 py-1 text-[11px] font-medium text-[var(--text-muted)]">
            代码编辑器 / IDE
          </DropdownMenuLabel>
          <DropdownMenuItem
            v-for="tool in ides"
            :key="tool.id"
            class="flex cursor-pointer items-center gap-2 rounded-[var(--radius-item)] px-2 py-1.5 text-[var(--text-primary)] outline-none data-[highlighted]:bg-[var(--surface-hover)]"
            @select="handleOpen(tool.id)"
          >
            <Code2 class="h-3.5 w-3.5 text-[var(--accent-cobalt)]" />
            <span>{{ tool.name }}</span>
          </DropdownMenuItem>
        </template>

        <DropdownMenuSeparator class="my-1 h-px bg-[var(--border-subtle)]" />
        <DropdownMenuLabel class="px-2 py-1 text-[11px] font-medium text-[var(--text-muted)]">
          AI 编程 CLI
        </DropdownMenuLabel>
        <DropdownMenuItem
          v-for="tool in aiClis"
          :key="tool.id"
          class="flex cursor-pointer items-center gap-2 rounded-[var(--radius-item)] px-2 py-1.5 text-[var(--text-primary)] outline-none data-[highlighted]:bg-[var(--surface-hover)]"
          @select="handleOpen(tool.id)"
        >
          <Sparkles class="h-3.5 w-3.5 text-[var(--accent-pulse)]" />
          <span>{{ tool.name }}</span>
        </DropdownMenuItem>
        <DropdownMenuItem
          v-if="appStore.settings.customCliCommand"
          class="flex cursor-pointer items-center gap-2 rounded-[var(--radius-item)] px-2 py-1.5 text-[var(--text-primary)] outline-none data-[highlighted]:bg-[var(--surface-hover)]"
          @select="handleOpen('custom_cli', appStore.settings.customCliCommand)"
        >
          <Terminal class="h-3.5 w-3.5 text-[var(--accent-amber)]" />
          <span>运行 {{ appStore.settings.customCliCommand }}</span>
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenuPortal>
  </DropdownMenuRoot>
</template>
