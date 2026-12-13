# GitPulse · 仓脉

跨平台的本地 Git 全局监控中枢（Tauri 2 + Rust + Vue 3 + SQLite），面向同时使用 Codex、Antigravity、Claude Code、IDEA 等多工具并行开发的场景。

## 核心特性

- **分层混合实时监听**：全量 `.git` 元数据常驻监听 + 活跃/置顶/当前查看仓库工作区热监听 + 60s 低频并发受控轮询兜底。
- **全类型 Git 仓库发现**：支持普通仓库、Git Worktree、Submodule、嵌套仓库、Bare Repository 与尚未首次提交的空仓库。
- **跨项目时间线与 Diff**：集中查看多项目提交、区分「最后提交 / 最后活动 / 最后修改」三种时间，支持单次提交变更文件与 Unified Diff 检视。
- **默认只读安全边界**：绝不自动提交/推送/切换分支/绕过 `safe.directory`，远程仓库地址自动脱敏；远端检查仅由单仓库详情页手动非交互触发。
- **跨平台桌面原生材质**：macOS 侧边栏原生 `NSVisualEffectView` 毛玻璃（自动检测系统「减弱透明度」并无感降级），Windows 纯色高对比表面，支持基于 View Transitions API 的锚点圆形波纹日夜切换。

## 本地开发

> 注意：前端构建与 Tauri 2 CLI 需要 Node.js `22.x`（参见 `.nvmrc`）以及 Rust 稳定版与系统 `git` CLI。

```bash
# 安装依赖
npm install

# 前端类型检查与构建
npm run typecheck
npm run build

# Rust 单元与集成测试
cargo test --manifest-path src-tauri/Cargo.toml

# 启动 Tauri 桌面开发环境
npm run tauri dev
```

## 相关文档

- [系统架构说明](docs/architecture.md)
- [前后端统一 IPC 契约](docs/ipc-contract.md)
