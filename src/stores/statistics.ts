import { defineStore } from "pinia";
import { ref } from "vue";
import { statisticsApi } from "@/api/statistics";
import type { StatisticsSummary } from "@/types/ipc";

export const useStatisticsStore = defineStore("statistics", () => {
  const days = ref<number>(7);
  const loading = ref(false);
  const summary = ref<StatisticsSummary>({
    days: 7,
    activeProjects: 0,
    totalCommits: 0,
    totalFilesChanged: 0,
    totalInsertions: 0,
    totalDeletions: 0,
    effectiveFilesChanged: 0,
    effectiveInsertions: 0,
    effectiveDeletions: 0,
    effectiveNetLines: 0,
    rawInsertions: 0,
    rawDeletions: 0,
    outlierCommitCount: 0,
    mergeCommitCount: 0,
    commitTypeBreakdown: [],
    originBreakdown: [],
    heatmapSeries: [],
    dailySeries: [],
    topRepositories: [],
  });

  async function load(nextDays?: number) {
    if (nextDays) {
      days.value = nextDays;
    }
    loading.value = true;
    try {
      summary.value = await statisticsApi.getStatistics(days.value);
    } finally {
      loading.value = false;
    }
  }

  return {
    days,
    loading,
    summary,
    load,
  };
});
