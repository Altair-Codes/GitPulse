import { ref } from "vue";
import { formatErrorMessage } from "@/api/client";
import { gitWriteApi } from "@/api/gitWrite";
import { pushToast } from "@/composables/useToast";
import { useAppStore } from "@/stores/app";
import { useRepositoriesStore } from "@/stores/repositories";
import { useSafetyStore } from "@/stores/safety";
import type { RepoSummary } from "@/types/ipc";

export interface DangerModalState {
  open: boolean;
  title: string;
  description: string;
  confirmLabel: string;
  autoSnapshotNotice: string | null;
  requiredBranchName: string | null;
  dangerLevel: "warning" | "danger";
  onConfirm: (typedBranchName: string | null) => Promise<void>;
}

export function useRepoWriteActions(
  getSummary: () => RepoSummary | null,
  onAfterSuccess?: () => void | Promise<void>
) {
  const appStore = useAppStore();
  const repoStore = useRepositoriesStore();
  const safetyStore = useSafetyStore();

  const writeBusy = ref(false);
  const dangerModal = ref<DangerModalState>({
    open: false,
    title: "",
    description: "",
    confirmLabel: "确认",
    autoSnapshotNotice: null,
    requiredBranchName: null,
    dangerLevel: "warning",
    onConfirm: async () => {},
  });

  function isBranchProtected(branchName: string | null | undefined): string | null {
    const br = branchName?.trim();
    if (!br) return null;
    const hit = appStore.settings.protectedBranches.some((pat) => {
      const p = pat.trim();
      if (!p) return false;
      return p.endsWith("*") ? br.startsWith(p.slice(0, -1)) : br === p;
    });
    return hit ? br : null;
  }

  async function runWrite<T>(fn: () => Promise<T>): Promise<T | null> {
    const repo = getSummary();
    if (!repo) return null;
    writeBusy.value = true;
    try {
      const out = await fn();
      await Promise.all([
        repoStore.refreshSingleRepo(repo.id).catch(() => {}),
        safetyStore.loadOverview().catch(() => {}),
      ]);
      if (onAfterSuccess) {
        await onAfterSuccess();
      }
      return out;
    } catch (err) {
      pushToast("Git 操作失败", "error", formatErrorMessage(err));
      await Promise.all([
        repoStore.refreshSingleRepo(repo.id).catch(() => {}),
        safetyStore.loadOverview().catch(() => {}),
      ]);
      return null;
    } finally {
      writeBusy.value = false;
    }
  }

  async function handleQuickSnapshot() {
    const repo = getSummary();
    if (!repo) return;
    writeBusy.value = true;
    try {
      await safetyStore.createManualSnapshot(
        repo.id,
        `仓库详情手动快照 (${repo.status.currentBranch || "HEAD"})`,
        "manual"
      );
      if (onAfterSuccess) await onAfterSuccess();
    } catch (err) {
      pushToast("创建快照失败", "error", formatErrorMessage(err));
    } finally {
      writeBusy.value = false;
    }
  }

  async function handlePull(rebase = false) {
    const repo = getSummary();
    if (!repo) return;
    const res = await runWrite(() => gitWriteApi.pull(repo.id, rebase));
    if (res) pushToast("拉取完成", "success", res.message);
  }

  async function handlePush(forceWithLease = false) {
    const repo = getSummary();
    if (!repo) return;
    const currentBr = repo.status.currentBranch;
    const protectedBr = isBranchProtected(currentBr);
    const needUpstream = !repo.status.upstreamBranch;

    if (forceWithLease || protectedBr) {
      const targetName = currentBr || "HEAD";
      dangerModal.value = {
        open: true,
        title: forceWithLease ? "强制推送确认 (force-with-lease)" : `受保护分支推送确认 · ${targetName}`,
        description: forceWithLease
          ? `您即将对「${targetName}」执行强制推送，可能覆盖远端提交历史。`
          : `分支「${targetName}」匹配受保护分支规则，推送到远端前请确认目标分支名。`,
        confirmLabel: forceWithLease ? "确认强制推送" : "确认推送",
        autoSnapshotNotice: null,
        requiredBranchName: targetName,
        dangerLevel: forceWithLease ? "danger" : "warning",
        onConfirm: async (typed) => {
          dangerModal.value.open = false;
          const res = await runWrite(() =>
            gitWriteApi.push({
              repositoryId: repo.id,
              forceWithLease,
              setUpstream: needUpstream,
              confirmBranchName: typed,
            })
          );
          if (res) pushToast("推送完成", "success", res.message);
        },
      };
      return;
    }

    const res = await runWrite(() =>
      gitWriteApi.push({
        repositoryId: repo.id,
        setUpstream: needUpstream,
      })
    );
    if (res) pushToast("推送完成", "success", res.message);
  }

  async function handleCreateBranch(name: string, checkout = true) {
    const repo = getSummary();
    const trimmed = name.trim();
    if (!repo || !trimmed) return;
    const res = await runWrite(() => gitWriteApi.createBranch(repo.id, trimmed, null, checkout));
    if (res) pushToast("分支已创建", "success", res.message);
  }

  async function handleSwitchBranch(branchName: string) {
    const repo = getSummary();
    if (!repo) return;
    const res = await runWrite(() => gitWriteApi.switchBranch(repo.id, branchName));
    if (res) pushToast("切换分支完成", "success", res.message);
  }

  async function handleMergeBranch(sourceBranch: string) {
    const repo = getSummary();
    if (!repo) return;
    dangerModal.value = {
      open: true,
      title: `合并分支「${sourceBranch}」到当前分支`,
      description: `即将执行 git merge --no-edit ${sourceBranch}。若存在冲突，可使用工作区中止按钮或从快照回滚。`,
      confirmLabel: "创建快照并合并",
      autoSnapshotNotice: "合并前将强制创建工作区与索引安全快照；快照失败则中止操作",
      requiredBranchName: null,
      dangerLevel: "warning",
      onConfirm: async () => {
        dangerModal.value.open = false;
        const res = await runWrite(() => gitWriteApi.mergeBranch(repo.id, sourceBranch, false));
        if (res) pushToast("合并完成", "success", res.message);
      },
    };
  }

  async function handleRebaseBranch(ontoBranch: string) {
    const repo = getSummary();
    if (!repo) return;
    const currentBr = repo.status.currentBranch;
    const protectedBr = isBranchProtected(currentBr);
    dangerModal.value = {
      open: true,
      title: `变基当前分支到「${ontoBranch}」`,
      description: `即将执行 git rebase ${ontoBranch}。Rebase 会改写本地提交历史，已推送到共享分支的历史不建议 Rebase。`,
      confirmLabel: "创建快照并变基",
      autoSnapshotNotice: "变基前将强制创建安全快照（含未跟踪文件保护）",
      requiredBranchName: protectedBr,
      dangerLevel: protectedBr ? "danger" : "warning",
      onConfirm: async (typed) => {
        dangerModal.value.open = false;
        const res = await runWrite(() => gitWriteApi.rebaseBranch(repo.id, ontoBranch, typed));
        if (res) pushToast("变基完成", "success", res.message);
      },
    };
  }

  function handleDeleteBranch(branchName: string, force = false) {
    const repo = getSummary();
    if (!repo) return;
    const protectedBr = isBranchProtected(branchName);
    dangerModal.value = {
      open: true,
      title: `删除本地分支「${branchName}」`,
      description: force
        ? `即将强制删除未合并分支「${branchName}」。删除后可通过代码时光机的「恢复被删分支」重建指针。`
        : `即将删除本地分支「${branchName}」。GitPulse 会记录该分支最后的 Commit Hash 并建立保护引用。`,
      confirmLabel: force ? "快照并强制删除" : "快照并删除分支",
      autoSnapshotNotice: "删除前将强制创建分支指针保护快照（refs/gitpulse/snapshots/...），随时可一键找回",
      requiredBranchName: protectedBr || (force ? branchName : null),
      dangerLevel: protectedBr || force ? "danger" : "warning",
      onConfirm: async (typed) => {
        dangerModal.value.open = false;
        const res = await runWrite(() =>
          gitWriteApi.deleteBranch(repo.id, branchName, force, typed)
        );
        if (res) pushToast("已删除分支", "success", res.message);
      },
    };
  }

  async function handleRevertCommit(commitHash: string, subject: string) {
    const repo = getSummary();
    if (!repo) return;
    const res = await runWrite(() => gitWriteApi.revertCommit(repo.id, commitHash));
    if (res) pushToast(`已通过新提交撤销「${subject}」`, "success", res.message);
  }

  async function handleCherryPick(commitHash: string, subject: string) {
    const repo = getSummary();
    if (!repo) return;
    const res = await runWrite(() => gitWriteApi.cherryPick(repo.id, commitHash));
    if (res) pushToast(`已拣选提交「${subject}」`, "success", res.message);
  }

  function handleResetToCommit(
    mode: "soft" | "mixed" | "hard",
    commitHash: string,
    shortHash: string
  ) {
    const repo = getSummary();
    if (!repo) return;
    const protectedBr = mode !== "soft" ? isBranchProtected(repo.status.currentBranch) : null;
    const modeLabel =
      mode === "hard"
        ? "彻底重置"
        : mode === "mixed"
          ? "回退并保留改动"
          : "仅移动分支指针";
    const modeDesc =
      mode === "hard"
        ? "彻底重置会将分支指针、暂存区和工作区代码全部恢复到该提交，未提交修改将被覆盖。"
        : mode === "mixed"
          ? "回退(留改动)会将分支指针和暂存区退回该提交，但保留当前工作区文件修改方便重新调整。"
          : "仅移动指针只改变当前分支指向的提交，保留暂存区和工作区全部内容。";

    dangerModal.value = {
      open: true,
      title: `${modeLabel}到提交 ${shortHash}`,
      description: `${modeDesc} 提示：如果这些提交已推送给团队共享，推荐改用「撤销此提交」生成反转提交，避免重写公共历史。`,
      confirmLabel: "创建快照并执行",
      autoSnapshotNotice: "执行前将强制备份当前工作区、暂存区与未跟踪文件到安全快照",
      requiredBranchName: protectedBr,
      dangerLevel: mode === "hard" || protectedBr ? "danger" : "warning",
      onConfirm: async (typed) => {
        dangerModal.value.open = false;
        const res = await runWrite(() =>
          gitWriteApi.reset({
            repositoryId: repo.id,
            mode,
            target: commitHash,
            confirmed: true,
            confirmBranchName: typed,
          })
        );
        if (res) pushToast("重置完成", "success", res.message);
      },
    };
  }

  return {
    writeBusy,
    dangerModal,
    isBranchProtected,
    handleQuickSnapshot,
    handlePull,
    handlePush,
    handleCreateBranch,
    handleSwitchBranch,
    handleMergeBranch,
    handleRebaseBranch,
    handleDeleteBranch,
    handleRevertCommit,
    handleCherryPick,
    handleResetToCommit,
  };
}
