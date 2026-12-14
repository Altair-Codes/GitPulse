import { defineStore } from "pinia";
import { ref } from "vue";
import { commitsApi } from "@/api/commits";
import type {
  CommitDetail,
  CommitItem,
  DiffPayload,
  GitEventItem,
  TimelineQuery,
} from "@/types/ipc";

export const useTimelineStore = defineStore("timeline", () => {
  const commits = ref<CommitItem[]>([]);
  const total = ref(0);
  const hasMore = ref(false);
  const events = ref<GitEventItem[]>([]);
  const loading = ref(false);

  const mode = ref<"all" | "local" | "unpushed" | "remote" | "events">("all");
  const excludeMerges = ref(false);
  const query = ref<TimelineQuery>({
    search: "",
    repositoryId: null,
    branch: null,
    author: null,
    onlyLocalUnpushed: false,
    originKind: null,
    excludeMerges: false,
    rangeDays: 30,
    limit: 50,
    offset: 0,
  });

  const selectedCommitDetail = ref<CommitDetail | null>(null);
  const selectedDiff = ref<DiffPayload | null>(null);
  const loadingDiff = ref(false);

  async function loadCommits(reset = true) {
    loading.value = true;
    try {
      if (reset) {
        query.value.offset = 0;
      }
      const originKind =
        mode.value === "local"
          ? "local"
          : mode.value === "unpushed"
            ? "local_unpushed"
            : mode.value === "remote"
              ? "remote_fetched"
              : null;
      const page = await commitsApi.listCommits({
        ...query.value,
        onlyLocalUnpushed: mode.value === "unpushed",
        originKind,
        excludeMerges: excludeMerges.value,
      });
      if (reset) {
        commits.value = page.items;
      } else {
        commits.value = [...commits.value, ...page.items];
      }
      total.value = page.total;
      hasMore.value = page.hasMore;
    } finally {
      loading.value = false;
    }
  }

  async function loadMore() {
    if (!hasMore.value || loading.value) return;
    query.value.offset = commits.value.length;
    await loadCommits(false);
  }

  async function loadEvents() {
    loading.value = true;
    try {
      events.value = await commitsApi.listGitEvents(query.value.repositoryId, 100);
    } finally {
      loading.value = false;
    }
  }

  async function selectCommit(commit: CommitItem) {
    loadingDiff.value = true;
    try {
      const [detail, diff] = await Promise.all([
        commitsApi.getCommitDetail(commit.id),
        commitsApi.getCommitFileDiff(commit.repositoryId, commit.commitHash),
      ]);
      selectedCommitDetail.value = detail;
      selectedDiff.value = diff;
    } finally {
      loadingDiff.value = false;
    }
  }

  async function loadFileDiff(repoId: string, commitHash: string, filePath?: string | null) {
    loadingDiff.value = true;
    try {
      selectedDiff.value = await commitsApi.getCommitFileDiff(repoId, commitHash, filePath);
    } finally {
      loadingDiff.value = false;
    }
  }

  function clearSelectedCommit() {
    selectedCommitDetail.value = null;
    selectedDiff.value = null;
  }

  return {
    commits,
    total,
    hasMore,
    events,
    loading,
    mode,
    excludeMerges,
    query,
    selectedCommitDetail,
    selectedDiff,
    loadingDiff,
    loadCommits,
    loadMore,
    loadEvents,
    selectCommit,
    loadFileDiff,
    clearSelectedCommit,
  };
});
