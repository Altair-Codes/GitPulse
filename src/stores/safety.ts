import { defineStore } from "pinia";
import { ref } from "vue";
import { safetyApi } from "@/api/safety";
import { pushToast } from "@/composables/useToast";
import type {
  OperationHistoryItem,
  SafetyOverview,
  SafetySnapshot,
} from "@/types/ipc";

export const useSafetyStore = defineStore("safety", () => {
  const overview = ref<SafetyOverview>({
    totalSnapshots: 0,
    pinnedSnapshots: 0,
    protectedRepositories: 0,
    totalSizeBytes: 0,
    retentionDays: 30,
    maxMb: 500,
    allowForcePush: false,
  });
  const snapshots = ref<SafetySnapshot[]>([]);
  const history = ref<OperationHistoryItem[]>([]);
  const loadingSnapshots = ref(false);
  const loadingHistory = ref(false);
  const restoringSnapshotId = ref<string | null>(null);

  const snapshotFilterRepoId = ref<string>("");
  const snapshotFilterTrigger = ref<string>("all");
  const historyFilterRepoId = ref<string>("");
  const historyFilterOp = ref<string>("all");
  const historyFilterStatus = ref<string>("all");

  async function loadOverview() {
    try {
      overview.value = await safetyApi.getOverview();
    } catch {
      // Non-fatal on startup
    }
  }

  async function loadSnapshots() {
    loadingSnapshots.value = true;
    try {
      const [ov, list] = await Promise.all([
        safetyApi.getOverview(),
        safetyApi.listSnapshots({
          repositoryId: snapshotFilterRepoId.value || null,
          triggerOp: snapshotFilterTrigger.value,
          limit: 120,
        }),
      ]);
      overview.value = ov;
      snapshots.value = list;
    } finally {
      loadingSnapshots.value = false;
    }
  }

  async function loadHistory() {
    loadingHistory.value = true;
    try {
      history.value = await safetyApi.listOperationHistory({
        repositoryId: historyFilterRepoId.value || null,
        operationType: historyFilterOp.value,
        status: historyFilterStatus.value,
        limit: 150,
      });
    } finally {
      loadingHistory.value = false;
    }
  }

  async function createManualSnapshot(
    repositoryId: string,
    label: string,
    triggerOp: "manual" | "ai_task" = "manual"
  ) {
    const snap = await safetyApi.createManualSnapshot(repositoryId, label, triggerOp);
    if (snap.skippedLargeFiles.length > 0) {
      pushToast(
        "快照已创建（部分大文件跳过）",
        "warning",
        `已创建恢复点，但跳过 ${snap.skippedLargeFiles.length} 个超过 10MB 的未跟踪文件`
      );
    } else {
      pushToast("已创建安全快照", "success", snap.label);
    }
    await loadSnapshots();
    return snap;
  }

  async function togglePinned(snap: SafetySnapshot) {
    const next = !snap.isPinned;
    await safetyApi.togglePinned(snap.id, next);
    snap.isPinned = next;
    await loadOverview();
    pushToast(next ? "已永久置顶保护" : "已取消置顶", "info", snap.label);
  }

  async function deleteSnapshot(snapshotId: string) {
    await safetyApi.deleteSnapshot(snapshotId);
    snapshots.value = snapshots.value.filter((s) => s.id !== snapshotId);
    await loadOverview();
    pushToast("已删除安全快照", "info");
  }

  async function cleanupExpired() {
    const res = await safetyApi.cleanupExpired();
    await loadSnapshots();
    if (res.deletedCount > 0) {
      const mb = (res.freedBytes / (1024 * 1024)).toFixed(2);
      pushToast(`清理了 ${res.deletedCount} 个过期/超额快照`, "success", `释放 ${mb} MB`);
    } else {
      pushToast("暂无可清理的过期快照", "info", "置顶快照始终保留");
    }
    return res;
  }

  return {
    overview,
    snapshots,
    history,
    loadingSnapshots,
    loadingHistory,
    restoringSnapshotId,
    snapshotFilterRepoId,
    snapshotFilterTrigger,
    historyFilterRepoId,
    historyFilterOp,
    historyFilterStatus,
    loadOverview,
    loadSnapshots,
    loadHistory,
    createManualSnapshot,
    togglePinned,
    deleteSnapshot,
    cleanupExpired,
  };
});
