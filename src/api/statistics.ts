import { browserMock, invokeCommand } from "./client";
import type { StatisticsSummary } from "@/types/ipc";

export const statisticsApi = {
  getStatistics: (days = 7) =>
    invokeCommand<StatisticsSummary>("get_statistics", { days }, () =>
      browserMock.statistics(days)
    ),
};
