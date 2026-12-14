import type { CommitConventionRule } from "@/types/ipc";

export const DEFAULT_COMMIT_CONVENTIONS: CommitConventionRule[] = [
  {
    id: "conv-feat",
    prefix: "feat",
    label: "新功能",
    description: "新增业务功能、页面或用户可见特性",
    example: "feat(finance): 支持收银台现金收款显示剩余积分",
    template: "feat({scope}): ",
    scopes: ["ui", "api", "core", "git"],
    color: null,
    enabled: true,
  },
  {
    id: "conv-fix",
    prefix: "fix",
    label: "问题修复",
    description: "修复线上缺陷、逻辑异常或界面样式问题",
    example: "fix(ui): 修复窄屏下仓库列表双胶囊挤压标题的问题",
    template: "fix({scope}): ",
    scopes: ["ui", "api", "sync", "db"],
    color: null,
    enabled: true,
  },
  {
    id: "conv-refactor",
    prefix: "refactor",
    label: "代码重构",
    description: "不改变外部行为的结构优化、模块拆分或代码清理",
    example: "refactor(watcher): 优化事件防抖与并发调度队列",
    template: "refactor({scope}): ",
    scopes: ["core", "ui", "store"],
    color: null,
    enabled: true,
  },
  {
    id: "conv-perf",
    prefix: "perf",
    label: "性能优化",
    description: "降低 CPU/内存占用、缩短冷启动或提升渲染帧率",
    example: "perf(scanner): 合并分支查询减少 SQLite 往返次数",
    template: "perf({scope}): ",
    scopes: ["scanner", "watcher", "render"],
    color: null,
    enabled: true,
  },
  {
    id: "conv-docs",
    prefix: "docs",
    label: "文档变更",
    description: "更新 README、接口文档、注释或变更日志",
    example: "docs: 补充多平台打包与签名配置说明",
    template: "docs: ",
    scopes: ["readme", "api"],
    color: null,
    enabled: true,
  },
  {
    id: "conv-style",
    prefix: "style",
    label: "样式格式",
    description: "纯 CSS 视觉微调、主题配色或代码格式化（不影响逻辑）",
    example: "style(theme): 调整 GitHub Dark 与 Darcula 对比度",
    template: "style({scope}): ",
    scopes: ["theme", "css", "format"],
    color: null,
    enabled: true,
  },
  {
    id: "conv-test",
    prefix: "test",
    label: "测试完善",
    description: "新增或补充单元测试、集成测试与回归用例",
    example: "test(git): 增加合并提交首父差异与统计单测",
    template: "test({scope}): ",
    scopes: ["unit", "e2e", "git"],
    color: null,
    enabled: true,
  },
  {
    id: "conv-chore",
    prefix: "chore",
    label: "工程杂项",
    description: "依赖升级、脚本调整、脚手架或配置文件维护",
    example: "chore: 升级 Tauri 2 依赖并清理临时构建脚本",
    template: "chore: ",
    scopes: ["deps", "config", "release"],
    color: null,
    enabled: true,
  },
  {
    id: "conv-ci",
    prefix: "ci",
    label: "构建与 CI",
    description: "修改 GitHub Actions、Jenkinsfile 或发布流水线",
    example: "ci(release): 增加 macOS Universal 与 Windows MSI 产物校验",
    template: "ci({scope}): ",
    scopes: ["actions", "jenkins", "release"],
    color: null,
    enabled: true,
  },
  {
    id: "conv-revert",
    prefix: "revert",
    label: "回退提交",
    description: "撤销先前的某次提交改动，不重写共享历史",
    example: "revert: 撤销误合入的实验性配置",
    template: "revert: ",
    scopes: [],
    color: null,
    enabled: true,
  },
];

export const DEFAULT_COMMIT_GUIDELINE_NOTES =
  "1. 格式建议：<type>(<scope>): <简明中文或英文说明>（冒号后保留一个空格）。\n2. 单次提交只聚焦一个明确目的，避免把功能开发与无关格式化混在同一次提交中。\n3. 涉及生产/主分支（main / master / master_sq）的高风险改动，提交或合并前请先创建安全快照。";

export function resolveRuleColorVar(rule: CommitConventionRule): string {
  if (rule.color && rule.color.trim()) {
    return rule.color.trim();
  }
  switch (rule.prefix.toLowerCase()) {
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
      return "var(--accent-cobalt)";
  }
}

export function buildFormattedPrefix(prefix: string, scope?: string | null): string {
  const cleanPrefix = prefix.trim();
  const cleanScope = (scope ?? "").trim();
  return cleanScope ? `${cleanPrefix}(${cleanScope}): ` : `${cleanPrefix}: `;
}

export function applyConventionToMessage(
  currentMessage: string,
  prefix: string,
  scope?: string | null
): string {
  const formattedPrefix = buildFormattedPrefix(prefix, scope);
  const lines = currentMessage.split("\n");
  const firstLine = lines[0] ?? "";
  // Strip any existing `type(scope)!: ` prefix while keeping the user's description body
  const stripped = firstLine.replace(/^[a-zA-Z0-9_-]{1,24}(?:\([^)\n]{1,42}\))?!?:\s*/, "");
  lines[0] = `${formattedPrefix}${stripped}`;
  return lines.join("\n");
}
