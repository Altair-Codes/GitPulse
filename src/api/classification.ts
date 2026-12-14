import { invokeCommand } from "./client";
import type {
  ClassificationApplyResult,
  ClassificationPreview,
  ClassificationRule,
  ClassificationRuleInput,
  RepoTag,
} from "@/types/ipc";

export const classificationApi = {
  listRules: () =>
    invokeCommand<ClassificationRule[]>("list_classification_rules", undefined, () => []),

  saveRule: (input: ClassificationRuleInput) =>
    invokeCommand<ClassificationRule>("save_classification_rule", { input }),

  deleteRule: (ruleId: string) =>
    invokeCommand<void>("delete_classification_rule", { ruleId }),

  previewRules: () =>
    invokeCommand<ClassificationPreview>(
      "preview_classification_rules",
      undefined,
      () => ({
        totalRepositories: 0,
        willUpdateGroups: 0,
        lockedGroupSkips: 0,
        willUpdateTags: 0,
        items: [],
      })
    ),

  applyRules: () =>
    invokeCommand<ClassificationApplyResult>("apply_classification_rules"),

  listTags: () => invokeCommand<RepoTag[]>("list_tags", undefined, () => []),

  addRepositoryTag: (repoId: string, name: string, color = "cobalt") =>
    invokeCommand<RepoTag[]>("add_repository_tag", { repoId, name, color }),

  removeRepositoryTag: (repoId: string, tagId: string) =>
    invokeCommand<RepoTag[]>("remove_repository_tag", { repoId, tagId }),
};
