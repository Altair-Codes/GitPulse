import type { BranchItem, CommitRefBadge } from "@/types/ipc";

/**
 * 将单个 BranchItem 转换为 IDEA 风格的 CommitRefBadge 列表：
 * - 若为本地分支且已与同名上游分支完全同步（ahead=0, behind=0），同时包含本地与远端 badge，
 *   以便 IdeaRefPillGroup 自动合并展示为 `origin & develop_sq`。
 */
export function buildBranchRefBadges(branch: BranchItem): CommitRefBadge[] {
  const shortName =
    branch.isRemote && branch.name.includes("/")
      ? branch.name.split("/").slice(1).join("/")
      : branch.name;

  const badges: CommitRefBadge[] = [
    {
      name: branch.name,
      shortName,
      kind: branch.isCurrent ? "head" : branch.isRemote ? "remote" : "local",
      isCurrent: branch.isCurrent,
    },
  ];

  if (!branch.isRemote && branch.upstream && branch.ahead === 0 && branch.behind === 0) {
    const upstreamShort = branch.upstream.includes("/")
      ? branch.upstream.split("/").slice(1).join("/")
      : branch.upstream;
    badges.push({
      name: branch.upstream,
      shortName: upstreamShort,
      kind: "remote",
      isCurrent: false,
    });
  }

  return badges;
}

/**
 * 将多个本地分支聚合成 IDEA 风格的合并引用数组（例如 `origin & develop_sq | origin & master_sq`）。
 */
export function buildCombinedLocalBranchBadges(
  branches: BranchItem[],
  maxCount = 6
): CommitRefBadge[] {
  const locals = branches
    .filter((b) => !b.isRemote)
    .sort((a, b) => Number(b.isCurrent) - Number(a.isCurrent));
  return locals.slice(0, maxCount).flatMap((b) => buildBranchRefBadges(b));
}
