<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { useRouter } from "vue-router";
import {
  Camera,
  Check,
  Download,
  Edit3,
  ExternalLink,
  Folder,
  FolderOpen,
  GitBranch,
  Pin,
  Plus,
  Star,
  Tag,
  Trash2,
  X,
} from "lucide-vue-next";
import { systemApi } from "@/api/system";
import { pushToast } from "@/composables/useToast";
import { useRepositoriesStore } from "@/stores/repositories";
import { useSafetyStore } from "@/stores/safety";
import type { RepoSummary } from "@/types/ipc";

const props = defineProps<{
  open: boolean;
  x: number;
  y: number;
  repo: RepoSummary | null;
}>();

const emit = defineEmits<{
  (e: "close"): void;
}>();

const router = useRouter();
const repoStore = useRepositoriesStore();
const safetyStore = useSafetyStore();

const renameMode = ref(false);
const renameInput = ref("");
const tagInput = ref("");
const menuRef = ref<HTMLElement | null>(null);

watch(
  () => [props.open, props.repo?.id] as const,
  ([isOpen]) => {
    if (isOpen && props.repo) {
      renameMode.value = false;
      renameInput.value = props.repo.customName || props.repo.name;
      tagInput.value = "";
    }
  }
);

const menuStyle = computed(() => {
  const vw = typeof window !== "undefined" ? window.innerWidth : 1280;
  const vh = typeof window !== "undefined" ? window.innerHeight : 800;
  const width = 264;
  const height = 470;
  const left = Math.max(8, Math.min(props.x, vw - width - 12));
  const top = Math.max(8, Math.min(props.y, vh - height - 12));
  return { left: `${left}px`, top: `${top}px`, width: `${width}px` };
});

const repoTagIds = computed(() => new Set(props.repo?.tags.map((t) => t.id) ?? []));

async function submitRename() {
  if (!props.repo) return;
  const val = renameInput.value.trim();
  const next = val === props.repo.name ? null : val || null;
  await repoStore.renameRepo(props.repo.id, next);
  emit("close");
}

async function resetName() {
  if (!props.repo) return;
  await repoStore.renameRepo(props.repo.id, null);
  emit("close");
}

async function assignGroup(groupId: string | null) {
  if (!props.repo) return;
  await repoStore.assignGroup(props.repo.id, groupId);
  const groupName = repoStore.groups.find((g) => g.id === groupId)?.name || "未分组";
  pushToast(`已将仓库归属至「${groupName}」`, "success", "已锁定手动分组，不会被自动规则覆盖");
  emit("close");
}

async function toggleTag(tagId: string, tagName: string) {
  if (!props.repo) return;
  if (repoTagIds.value.has(tagId)) {
    await repoStore.removeTagFromRepo(props.repo.id, tagId);
  } else {
    await repoStore.addTagToRepo(props.repo.id, tagName);
  }
}

async function addNewTag() {
  if (!props.repo) return;
  const name = tagInput.value.trim();
  if (!name) return;
  await repoStore.addTagToRepo(props.repo.id, name);
  tagInput.value = "";
}

async function quickSnapshot() {
  if (!props.repo) return;
  const r = props.repo;
  emit("close");
  await safetyStore.createManualSnapshot(r.id, `右键快速快照 (${r.status.currentBranch || "HEAD"})`);
}

async function quickSync() {
  if (!props.repo) return;
  const id = props.repo.id;
  emit("close");
  await repoStore.syncSingleRepo(id);
}

async function openFolder() {
  if (!props.repo) return;
  const p = props.repo.rootPath;
  emit("close");
  await systemApi.openInExternalTool("finder", p).catch(() => {});
}

function openTopology() {
  if (!props.repo) return;
  const id = props.repo.id;
  emit("close");
  router.push({ path: "/branches", query: { repoId: id } });
}

function openFullDetail() {
  if (!props.repo) return;
  const id = props.repo.id;
  emit("close");
  router.push(`/repositories/${id}`);
}

function openDeleteModal() {
  if (!props.repo) return;
  const target = props.repo;
  emit("close");
  repoStore.openDeleteModal(target);
}

function onKeyDown(e: KeyboardEvent) {
  if (e.key === "Escape" && props.open) {
    emit("close");
  }
}

onMounted(() => window.addEventListener("keydown", onKeyDown));
onUnmounted(() => window.removeEventListener("keydown", onKeyDown));
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open && repo"
      class="fixed inset-0 z-50"
      @click="emit('close')"
      @contextmenu.prevent="emit('close')"
    >
      <div
        ref="menuRef"
        class="fixed z-50 overflow-hidden rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-elevated)] shadow-[var(--shadow-popover)] backdrop-blur-md"
        :style="menuStyle"
        @click.stop
        @contextmenu.stop.prevent
      >
        <!-- Header -->
        <div class="border-b border-[var(--border-subtle)] bg-[var(--surface-subtle)]/50 px-3 py-2">
          <div class="truncate text-[12px] font-semibold text-[var(--text-primary)]">
            {{ repo.customName || repo.name }}
          </div>
          <div class="truncate font-mono text-[10px] text-[var(--text-muted)]">
            {{ repo.name }}
          </div>
        </div>

        <div class="max-h-[420px] space-y-2 overflow-y-auto p-2 text-[12px]">
          <!-- Rename / Alias -->
          <div class="space-y-1.5">
            <button
              v-if="!renameMode"
              type="button"
              class="flex w-full items-center gap-2 rounded-[var(--radius-item)] px-2 py-1.5 text-left text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
              @click="renameMode = true"
            >
              <Edit3 class="h-3.5 w-3.5 text-[var(--accent-cobalt)]" />
              <span>{{ repo.customName ? "修改显示名称 / 别名" : "命名 / 设置项目别名" }}</span>
            </button>
            <div v-else class="space-y-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-2">
              <div class="flex items-center justify-between text-[11px] text-[var(--text-muted)]">
                <span>自定义显示名称</span>
                <button
                  v-if="repo.customName"
                  type="button"
                  class="text-[var(--accent-cobalt)] hover:underline"
                  @click="resetName"
                >
                  恢复原名
                </button>
              </div>
              <input
                v-model="renameInput"
                type="text"
                placeholder="例如：物业社区 AI 前端"
                class="h-7 w-full rounded border border-[var(--border-strong)] bg-[var(--surface-subtle)] px-2 text-[11.5px] text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
                autofocus
                @keydown.enter="submitRename"
              />
              <div class="flex justify-end gap-1">
                <button
                  type="button"
                  class="rounded border border-[var(--border-subtle)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)]"
                  @click="renameMode = false"
                >
                  取消
                </button>
                <button
                  type="button"
                  class="rounded bg-[var(--accent-cobalt)] px-2 py-0.5 text-[11px] font-medium text-white"
                  @click="submitRename"
                >
                  保存
                </button>
              </div>
            </div>
          </div>

          <!-- Project Group Assignment -->
          <div class="border-t border-[var(--border-subtle)]/70 pt-2">
            <div class="mb-1 flex items-center gap-1.5 px-2 text-[10.5px] font-medium text-[var(--text-muted)]">
              <Folder class="h-3 w-3" /> 归属项目分组
            </div>
            <div class="space-y-0.5">
              <button
                v-for="g in repoStore.groups"
                :key="g.id"
                type="button"
                class="flex w-full items-center justify-between rounded-[var(--radius-item)] px-2 py-1 text-left text-[11.5px] hover:bg-[var(--surface-hover)]"
                :class="repo.groupId === g.id ? 'bg-[var(--surface-active)] font-medium text-[var(--text-primary)]' : 'text-[var(--text-secondary)]'"
                @click="assignGroup(g.id)"
              >
                <span class="truncate">{{ g.name }}</span>
                <Check v-if="repo.groupId === g.id" class="h-3.5 w-3.5 text-[var(--accent-pulse)]" />
              </button>
              <button
                v-if="repo.groupId"
                type="button"
                class="flex w-full items-center justify-between rounded-[var(--radius-item)] px-2 py-1 text-left text-[11.5px] text-[var(--text-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
                @click="assignGroup(null)"
              >
                <span>移出当前分组（未分组）</span>
                <X class="h-3 w-3" />
              </button>
            </div>
          </div>

          <!-- Tags Quick Manager -->
          <div class="border-t border-[var(--border-subtle)]/70 pt-2">
            <div class="mb-1.5 flex items-center gap-1.5 px-2 text-[10.5px] font-medium text-[var(--text-muted)]">
              <Tag class="h-3 w-3" /> 快捷添加 / 切换标签
            </div>
            <div v-if="repoStore.tags.length > 0" class="mb-1.5 flex flex-wrap gap-1 px-1.5">
              <button
                v-for="t in repoStore.tags.slice(0, 14)"
                :key="t.id"
                type="button"
                class="inline-flex items-center gap-1 rounded-[var(--radius-pill)] border px-2 py-0.5 text-[10.5px] transition-colors"
                :class="
                  repoTagIds.has(t.id)
                    ? 'border-[var(--accent-cobalt)] bg-[var(--accent-cobalt-bg)] text-[var(--accent-cobalt)]'
                    : 'border-[var(--border-subtle)] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]'
                "
                @click="toggleTag(t.id, t.name)"
              >
                <Check v-if="repoTagIds.has(t.id)" class="h-2.5 w-2.5" />
                {{ t.name }}
              </button>
            </div>
            <div class="flex items-center gap-1 px-1.5">
              <input
                v-model="tagInput"
                type="text"
                placeholder="输入新标签按回车..."
                class="h-6 flex-1 rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 text-[11px] text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
                @keydown.enter="addNewTag"
              />
              <button
                type="button"
                class="inline-flex h-6 items-center rounded bg-[var(--accent-cobalt)] px-2 text-[10.5px] text-white disabled:opacity-45"
                :disabled="!tagInput.trim()"
                @click="addNewTag"
              >
                <Plus class="h-3 w-3" />
              </button>
            </div>
          </div>

          <!-- Quick Navigation & Operations -->
          <div class="space-y-0.5 border-t border-[var(--border-subtle)]/70 pt-2">
            <button
              type="button"
              class="flex w-full items-center gap-2 rounded-[var(--radius-item)] px-2 py-1.5 text-left font-medium text-[var(--accent-pulse)] hover:bg-[var(--surface-hover)]"
              @click="quickSync"
            >
              <Download class="h-3.5 w-3.5" />
              <span>一键同步（拉取远端提交）</span>
            </button>
            <button
              type="button"
              class="flex w-full items-center gap-2 rounded-[var(--radius-item)] px-2 py-1.5 text-left text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
              @click="openTopology"
            >
              <GitBranch class="h-3.5 w-3.5 text-[var(--accent-cobalt)]" />
              <span>查看分支拓扑与提交图</span>
            </button>
            <button
              type="button"
              class="flex w-full items-center gap-2 rounded-[var(--radius-item)] px-2 py-1.5 text-left text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
              @click="quickSnapshot"
            >
              <Camera class="h-3.5 w-3.5 text-[var(--accent-pulse)]" />
              <span>立即创建安全快照</span>
            </button>
            <button
              type="button"
              class="flex w-full items-center gap-2 rounded-[var(--radius-item)] px-2 py-1.5 text-left text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
              @click="repoStore.toggleFavorite(repo); emit('close')"
            >
              <Star class="h-3.5 w-3.5" :class="repo.isFavorite ? 'fill-[var(--accent-amber)] text-[var(--accent-amber)]' : ''" />
              <span>{{ repo.isFavorite ? "取消收藏" : "收藏此仓库" }}</span>
            </button>
            <button
              type="button"
              class="flex w-full items-center gap-2 rounded-[var(--radius-item)] px-2 py-1.5 text-left text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
              @click="repoStore.togglePinned(repo); emit('close')"
            >
              <Pin class="h-3.5 w-3.5" :class="repo.isPinned ? 'text-[var(--accent-pulse)]' : ''" />
              <span>{{ repo.isPinned ? "取消置顶" : "置顶显示" }}</span>
            </button>
            <button
              type="button"
              class="flex w-full items-center gap-2 rounded-[var(--radius-item)] px-2 py-1.5 text-left text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
              @click="openFullDetail"
            >
              <ExternalLink class="h-3.5 w-3.5" />
              <span>在独立详情页打开</span>
            </button>
            <button
              type="button"
              class="flex w-full items-center gap-2 rounded-[var(--radius-item)] px-2 py-1.5 text-left text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
              @click="openFolder"
            >
              <FolderOpen class="h-3.5 w-3.5" />
              <span>在访达中打开目录</span>
            </button>
          </div>

          <div class="border-t border-[var(--border-subtle)]/70 pt-2">
            <button
              type="button"
              class="flex w-full items-center gap-2 rounded-[var(--radius-item)] px-2 py-1.5 text-left font-medium text-[var(--accent-crimson)] hover:bg-[var(--accent-crimson-bg)]/50"
              @click="openDeleteModal"
            >
              <Trash2 class="h-3.5 w-3.5" />
              <span>删除仓库 / 清理记录...</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  </Teleport>
</template>
