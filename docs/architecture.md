# GitPulse（仓脉）系统架构说明

## 1. 产品定位与边界

GitPulse 是面向多 AI 编程工具并行开发场景的**轻量级本地 Git 全局监控中枢**（Tauri 2 + Rust + Vue 3 + SQLite）。

- **本地离线优先**：全部状态、索引与统计保存在本地 SQLite（WAL 模式），无服务端依赖。
- **默认只读安全红线**：
  - 绝不自动执行 `commit` / `push` / `checkout` / `branch -D` / 修改 Git Hooks / 绕过 `safe.directory`。
  - 绝不在数据库或界面中保存含凭证（Token/Password）的远程仓库地址。
  - 所有 Git CLI 调用通过独立参数数组执行，注入 `LC_ALL=C`、`GIT_TERMINAL_PROMPT=0`、`GIT_OPTIONAL_LOCKS=0`。
  - 仅单仓库详情页提供手动「检查远端 (Fetch)」按钮，仍强制非交互模式与超时控制。

## 2. 分层混合监听架构

```text
AI / IDE / 终端操作
   │
   ├─► Tier 1: 全量 .git 元数据实时监听 (Notify)
   │      └─ 监听所有可访问仓库的 git_dir / common_git_dir（HEAD、index、refs、logs、packed-refs、FETCH_HEAD、worktrees）
   │
   ├─► Tier 2: 活跃工作区实时过滤监听 (Notify)
   │      └─ 仅对「当前详情仓库 + 收藏/置顶 + 最近活跃 Top N（默认30）」开启工作区过滤监听
   │      └─ 在事件入口即忽略 node_modules / target / dist / .git 等噪声
   │
   └─► Tier 3: 低频轮询兜底 (Tokio Scheduler)
          └─ 默认 60s 周期，Semaphore(4) 限流；窗口重新聚焦时增量补扫
          └─ 发现静默仓库活动后自动提升其活跃时间，下轮重平衡晋升至 Tier 2
   │
   ▼
防抖去重队列 (默认 700ms/仓库) ─► Git Inspector (Porcelain v2 / for-each-ref / log / worktree / reflog)
   │
   ▼
SQLite 批量事务落库 (13 张表, repository_id + commit_hash 去重)
   │
   ▼
Tauri Event 增量推送 (repositories-changed / timeline-updated / watcher-state) ─► Vue 3 Pinia Store
```

## 3. 跨平台桌面材质与主题架构

- **macOS**：
  - 窗口启用原生叠加标题栏（`TitleBarStyle::Overlay`）与透明底层；
  - 启动及系统设置变更时检测 `com.apple.universalaccess reduceTransparency` 与前端 `prefers-reduced-transparency`；
  - 未开启减弱透明度且用户启用毛玻璃时，对窗口应用 `Effect::Sidebar`（`NSVisualEffectView`），仅左侧导航栏保持通透，主内容画布保留高对比度纯净表面；开启减弱透明度时自动无缝降级为纯色。
- **Windows**：
  - 使用标准原生窗口装饰与锐利纯色表面，后台 Git 子进程自动设置 `CREATE_NO_WINDOW` 避免黑框闪烁。
- **日/夜主题切换**：
  - 支持 `light` / `dark` / `system`；点击切换按钮使用 View Transitions API 从按钮锚点触发 `420ms` 圆形波纹扩散过渡（`prefers-reduced-motion` 下自动瞬切），并同步调用 Tauri 原生 `setTheme`。
