import { browserMock, invokeCommand } from "./client";
import type {
  CommitDetail,
  DiffPayload,
  GitEventItem,
  TimelinePage,
  TimelineQuery,
} from "@/types/ipc";

export const commitsApi = {
  listCommits: (query: TimelineQuery = {}) =>
    invokeCommand<TimelinePage>("list_commits", { query }, browserMock.timeline),

  listGitEvents: (repositoryId?: string | null, limit = 80) =>
    invokeCommand<GitEventItem[]>(
      "list_git_events",
      { query: { repositoryId: repositoryId ?? null, limit } },
      () => browserMock.events(repositoryId)
    ),

  getCommitDetail: (commitId: string) =>
    invokeCommand<CommitDetail>("get_commit_detail", { commitId }, () =>
      browserMock.commitDetail(commitId)
    ),

  getCommitFileDiff: (repoId: string, commitHash: string, filePath?: string | null) =>
    invokeCommand<DiffPayload>(
      "get_commit_file_diff",
      { repoId, commitHash, filePath: filePath ?? null },
      () => browserMock.diff(commitHash, filePath)
    ),
};
