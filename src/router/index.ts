import { createRouter, createWebHashHistory } from "vue-router";

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: "/", name: "dashboard", component: () => import("@/views/dashboard/DashboardView.vue") },
    { path: "/repositories", name: "repositories", component: () => import("@/views/repositories/RepositoriesView.vue") },
    { path: "/repositories/:id", name: "repository-detail", component: () => import("@/views/repository-detail/RepositoryDetailView.vue") },
    { path: "/activity", name: "activity", component: () => import("@/views/activity/ActivityTimelineView.vue") },
    { path: "/branches", name: "branches", component: () => import("@/views/branches/BranchesView.vue") },
    { path: "/worktrees", name: "worktrees", component: () => import("@/views/worktrees/WorktreesView.vue") },
    { path: "/pending", name: "pending", component: () => import("@/views/pending/PendingView.vue") },
    { path: "/statistics", name: "statistics", component: () => import("@/views/statistics/StatisticsView.vue") },
    { path: "/safety", name: "safety", component: () => import("@/views/safety/SafetyCenterView.vue") },
    { path: "/stashes", name: "stashes", component: () => import("@/views/stashes/StashesView.vue") },
    { path: "/history", name: "history", component: () => import("@/views/history/OperationHistoryView.vue") },
    { path: "/batch", name: "batch", component: () => import("@/views/batch/BatchOperationsView.vue") },
    { path: "/pipelines", name: "pipelines", component: () => import("@/views/pipelines/ReleasePipelinesView.vue") },
    { path: "/conventions", name: "conventions", component: () => import("@/views/conventions/CommitConventionsView.vue") },
    { path: "/settings", name: "settings", component: () => import("@/views/settings/SettingsView.vue") },
  ],
});

export default router;
