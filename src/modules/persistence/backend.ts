import type { WorkspaceMode } from "../core/workspace-mode";
import type { ConnectionRemovalPreview } from "../core/project-assets";
import type { SkillSetupPreview } from "../core/portable-skills";
import { invoke } from "@tauri-apps/api/core";
import type {
  AgentProfile,
  AgentGroup,
  AgentGroupApplicationPreview,
  AgentGroupDraft,
  AgentLibraryEntry,
  AgentSession,
  AskCodexHistoryEntry,
  AskCodexHistorySummary,
  BootstrapState,
  BundledSkill,
  CollaborationRun,
  DiscussionSummary,
  FollowUpInputCandidate,
  ContextSelection,
  ConversationCompression,
  CreatorPrompts,
  DeliveryWorkflow,
  CliInstallStatus,
  Environment,
  DecisionCategory,
  DefinitionProposal,
  GitHubSourceInspection,
  GitHubSourceItemDetail,
  LibraryDefinitionMutationResult,
  LibraryImportResult,
  LibraryInventory,
  OpenInMeReaderResult,
  Project,
  ProjectMemoryStatus,
  PortableBackfillResult,
  PortableProjectPreview,
  ProjectArchiveExport,
  ProjectDecision,
  ProjectAssetRecommendation,
  ProjectDefinitionDraft,
  ProjectSetupInventory,
  ProjectSkillMutationResult,
  ProjectRecommendationReport,
  ProjectRecommendationPreferences,
  SkillCreationResult,
  SkillCatalogEntry,
  SkillInventory,
  PluginSearchPage,
  PluginDetail,
  PluginInstallResult,
  ProjectStorageSummary,
  EfficiencyReceipts,
  RepositoryDiff,
  RepositoryOperationResult,
  RepositoryStatus,
  RepositoryPushSnapshot,
  RoutingTier,
  AgentExecutionTarget,
  RunPlanPreview,
  RunHistory,
  SessionHistoryPage,
  RuntimeCapacity,
  RuntimeModel,
  RuntimeProvider,
  ProviderConnection,
  RuntimeSession,
  MachinePermissionState,
  SandboxLevel,
  ScheduledWorkflow,
  ScheduledWorkflowRun,
  SchedulerDispatch,
  ScheduleTriggerKind,
  TaskDispatch,
  TaskAttachment,
  TerminalSessionInfo,
  TaskRun,
  TeamRunTemplateId,
  StartCollaborationRequest,
  WorkflowTemplate,
  WorkflowStepLaunch,
  AgentTeamPackDraft,
  AgentTeamPackInspection,
  AgentTeamPackInstallResult,
  AgentTeamPackTemplateSummary,
} from "../core/types";

export const backend = {
  getWorkspaceMode: () => invoke<WorkspaceMode>("get_workspace_mode"),
  setWorkspaceMode: (mode: WorkspaceMode) =>
    invoke<WorkspaceMode>("set_workspace_mode", { mode }),
  bootstrap: () => invoke<BootstrapState>("bootstrap"),
  serviceHealth: () => invoke<string[]>("get_service_health"),
  createProject: (path: string) => invoke<Project>("create_project", { path }),
  resolveProjectDirectory: (path: string) =>
    invoke<string>("resolve_project_directory", { path }),
  previewPortableSkills: (path: string, selected?: string[]) =>
    invoke<SkillSetupPreview>("preview_portable_skills", {
      path,
      selected: selected ?? null,
    }),
  applyPortableSkills: (
    path: string,
    selected: string[],
    fingerprint: string,
  ) =>
    invoke<SkillSetupPreview>("apply_portable_skills", {
      path,
      selected,
      fingerprint,
    }),
  inspectPortableProject: (path: string) =>
    invoke<PortableProjectPreview>("inspect_portable_project", { path }),
  restorePortableProject: (path: string) =>
    invoke<Project>("restore_portable_project", { path }),
  getProjectMemoryStatus: (projectId: string) =>
    invoke<ProjectMemoryStatus>("get_project_memory_status", { projectId }),
  enableProjectMemory: (projectId: string) =>
    invoke<ProjectMemoryStatus>("enable_project_memory", { projectId }),
  disableProjectMemory: (projectId: string) =>
    invoke<ProjectMemoryStatus>("disable_project_memory", { projectId }),
  publishProjectDiscussions: (projectId: string) =>
    invoke<PortableBackfillResult>("publish_project_discussions", {
      projectId,
    }),
  retryPortableDiscussionSave: (
    runId: string,
    preserveExternalChanges = false,
  ) =>
    invoke<CollaborationRun>("retry_portable_discussion_save", {
      runId,
      preserveExternalChanges,
    }),
  removePortableProjectRecord: (projectId: string, confirmation: string) =>
    invoke<void>("remove_portable_project_record", {
      projectId,
      confirmation,
    }),
  revealPortableProjectFolder: (projectId: string) =>
    invoke<void>("reveal_portable_project_folder", { projectId }),
  revealDiscussionMarkdown: (runId: string) =>
    invoke<void>("reveal_discussion_markdown", { runId }),
  openDiscussionInMeReader: (runId: string) =>
    invoke<OpenInMeReaderResult>("open_discussion_in_mereader", { runId }),
  openMeReaderWebsite: () => invoke<void>("open_mereader_website"),
  openExternalUrl: (url: string) => invoke<void>("open_external_url", { url }),
  /** Open an http(s) link from AI or research content in the default browser. */
  openWebUrl: (url: string) => invoke<void>("open_web_url", { url }),
  getProjectStorageSummary: (projectId: string) =>
    invoke<ProjectStorageSummary>("get_project_storage_summary", { projectId }),
  listDetachedProjects: () =>
    invoke<ProjectStorageSummary[]>("list_detached_projects"),
  detachProject: (projectId: string) =>
    invoke<void>("detach_project", { projectId }),
  reattachProject: (projectId: string, path: string) =>
    invoke<Project>("reattach_project", { projectId, path }),
  exportProjectArchive: (projectId: string, path: string) =>
    invoke<ProjectArchiveExport>("export_project_archive", {
      projectId,
      path,
    }),
  exportAndDeleteProjectArchive: (projectId: string, path: string) =>
    invoke<ProjectArchiveExport>("export_and_delete_project_archive", {
      projectId,
      path,
    }),
  exportMarkdown: (path: string, contents: string) =>
    invoke<string>("export_markdown", { path, contents }),
  importProjectArchive: (archivePath: string, projectPath: string) =>
    invoke<Project>("import_project_archive", { archivePath, projectPath }),
  deleteProjectPermanently: (projectId: string) =>
    invoke<void>("delete_project_permanently", { projectId }),
  selectProject: (projectId: string) =>
    invoke<void>("select_project", { projectId }),
  refreshProject: (projectId: string) =>
    invoke<Project>("refresh_project", { projectId }),
  getRepositoryStatus: (projectId: string, environmentId?: string | null) =>
    invoke<RepositoryStatus>("get_repository_status", {
      projectId,
      environmentId,
    }),
  getRepositoryDiff: (
    projectId: string,
    environmentId: string | null,
    path: string,
  ) =>
    invoke<RepositoryDiff>("get_repository_diff", {
      projectId,
      environmentId,
      path,
    }),
  commitRepositoryChanges: (
    projectId: string,
    environmentId: string | null,
    paths: string[],
    message: string,
  ) =>
    invoke<RepositoryOperationResult>("commit_repository_changes", {
      projectId,
      environmentId,
      paths,
      message,
    }),
  pullRepository: (
    projectId: string,
    environmentId: string | null,
    expectedBranch: string,
    expectedUpstream: string,
  ) =>
    invoke<RepositoryOperationResult>("pull_repository", {
      projectId,
      environmentId,
      expectedBranch,
      expectedUpstream,
    }),
  pushRepository: (
    projectId: string,
    environmentId: string | null,
    expectedBranch: string,
    expectedUpstream: string,
    expectedAhead: number,
    expectedSnapshot: RepositoryPushSnapshot,
  ) =>
    invoke<RepositoryOperationResult>("push_repository", {
      projectId,
      environmentId,
      expectedBranch,
      expectedUpstream,
      expectedAhead,
      expectedSnapshot,
    }),
  revealProjectFolder: (projectId: string) =>
    invoke<void>("reveal_project_folder", { projectId }),
  openLibrarySkillLocation: (
    projectId: string,
    scanRoots: string[],
    sourcePath: string,
    expectedFingerprint: string,
    action: "reveal" | "terminal",
  ) =>
    invoke<void>("open_library_skill_location", {
      projectId,
      scanRoots,
      sourcePath,
      expectedFingerprint,
      action,
    }),
  listRuntimeProviders: () =>
    invoke<RuntimeProvider[]>("list_runtime_providers"),
  getMachinePermissionState: () =>
    invoke<MachinePermissionState>("get_machine_permission_state"),
  setMachinePermissionCeiling: (ceiling: SandboxLevel) =>
    invoke<MachinePermissionState>("set_machine_permission_ceiling", {
      ceiling,
    }),
  listProjectEnvironments: (projectId: string) =>
    invoke<Environment[]>("list_project_environments", { projectId }),
  createManagedEnvironment: (projectId: string, name: string) =>
    invoke<Environment>("create_managed_environment", { projectId, name }),
  archiveEnvironment: (environmentId: string) =>
    invoke<Environment>("archive_environment", { environmentId }),
  removeManagedEnvironment: (projectId: string, environmentId: string) =>
    invoke<Environment>("remove_managed_environment", {
      projectId,
      environmentId,
    }),
  reconcileProjectEnvironments: (projectId: string) =>
    invoke<Environment[]>("reconcile_project_environments", { projectId }),
  getCliInstallStatus: () => invoke<CliInstallStatus>("get_cli_install_status"),
  installCli: (directory: string) =>
    invoke<CliInstallStatus>("install_cli", { directory }),
  removeCli: () => invoke<CliInstallStatus>("remove_cli"),
  listProviderConnections: () =>
    invoke<ProviderConnection[]>("list_provider_connections"),
  testProviderConnection: (
    connectionId: string,
    apiKey: string | null = null,
    baseUrl: string | null = null,
  ) =>
    invoke<ProviderConnection>("test_provider_connection", {
      connectionId,
      apiKey,
      baseUrl,
    }),
  startClaudeCliLogin: () =>
    invoke<ProviderConnection>("start_claude_cli_login"),
  listProviderModels: (providerId: string, connectionId: string) =>
    invoke<RuntimeModel[]>("list_provider_models", {
      providerId,
      connectionId,
    }),
  saveAnthropicPlatformKey: (apiKey: string) =>
    invoke<void>("save_anthropic_platform_key", { apiKey }),
  deleteAnthropicPlatformKey: () =>
    invoke<void>("delete_anthropic_platform_key"),
  saveOpenAICompatibleConnection: (
    connectionId: string | null,
    name: string,
    baseUrl: string,
  ) =>
    invoke<ProviderConnection>("save_openai_compatible_connection", {
      connectionId,
      name,
      baseUrl,
    }),
  getRuntimeCapacity: () => invoke<RuntimeCapacity>("get_runtime_capacity"),
  setMaxLiveSessions: (maxLiveSessions: number) =>
    invoke<RuntimeCapacity>("set_max_live_sessions", { maxLiveSessions }),
  closeRuntimeSession: (sessionId: string) =>
    invoke<RuntimeCapacity>("close_runtime_session", { sessionId }),
  setProjectDefaultProvider: (projectId: string, providerId: string) =>
    invoke<Project>("set_project_default_provider", {
      projectId,
      providerId,
    }),
  listSkillCatalog: (projectId?: string) =>
    invoke<SkillCatalogEntry[]>("list_skill_catalog", { projectId }),
  listSkillInventory: (projectId: string, forceReload = false) =>
    invoke<SkillInventory>("list_skill_inventory", { projectId, forceReload }),
  searchSkillPlugins: (
    projectId: string,
    query: string,
    cursor?: string | null,
  ) =>
    invoke<PluginSearchPage>("search_skill_plugins", {
      projectId,
      query,
      cursor: cursor ?? null,
    }),
  readSkillPlugin: (projectId: string, pluginName: string) =>
    invoke<PluginDetail>("read_skill_plugin", { projectId, pluginName }),
  installSkillPlugin: (projectId: string, pluginName: string) =>
    invoke<PluginInstallResult>("install_skill_plugin", {
      projectId,
      pluginName,
    }),
  uninstallSkillPlugin: (projectId: string, pluginId: string) =>
    invoke<void>("uninstall_skill_plugin", { projectId, pluginId }),
  setSkillEnabled: (projectId: string, path: string, enabled: boolean) =>
    invoke<void>("set_skill_enabled", { projectId, path, enabled }),
  listAgentGroups: (includeArchived = false) =>
    invoke<AgentGroup[]>("list_agent_groups", { includeArchived }),
  recommendAgentGroup: (projectId: string) =>
    invoke<string | null>("recommend_agent_group", { projectId }),
  recommendProjectAssets: (projectId: string) =>
    invoke<ProjectRecommendationReport>("recommend_project_assets", {
      projectId,
    }),
  validateProjectRecommendation: (
    projectId: string,
    reportId: string,
    recommendationId: string,
  ) =>
    invoke<ProjectAssetRecommendation>("validate_project_recommendation", {
      projectId,
      reportId,
      recommendationId,
    }),
  getProjectRecommendationPreferences: (projectId: string) =>
    invoke<ProjectRecommendationPreferences | null>(
      "get_project_recommendation_preferences",
      { projectId },
    ),
  saveProjectRecommendationPreferences: (
    projectId: string,
    preferences: ProjectRecommendationPreferences,
  ) =>
    invoke<ProjectRecommendationPreferences>(
      "save_project_recommendation_preferences",
      { projectId, preferences },
    ),
  clearProjectRecommendationPreferences: (projectId: string) =>
    invoke<void>("clear_project_recommendation_preferences", { projectId }),
  continueWithoutAgentGroup: (projectId: string) =>
    invoke<Project>("continue_without_agent_group", { projectId }),
  listAgentTeamPackTemplates: () =>
    invoke<AgentTeamPackTemplateSummary[]>("list_agent_team_pack_templates"),
  getAgentTeamPackTemplate: (packId: string) =>
    invoke<AgentTeamPackInspection>("get_agent_team_pack_template", { packId }),
  inspectAgentTeamPack: (path: string) =>
    invoke<AgentTeamPackInspection>("inspect_agent_team_pack", { path }),
  requestAgentTeamPackProposal: (
    projectId: string,
    brief: string,
    draftFingerprint: string,
  ) =>
    invoke<DefinitionProposal>("request_agent_team_pack_proposal", {
      projectId,
      brief,
      draftFingerprint,
    }),
  installAgentTeamPack: (
    projectId: string,
    pack: AgentTeamPackDraft,
    expectedFingerprint?: string,
    conflictStrategy: "default" | "copy" | "reuse" | "exclude" = "default",
  ) =>
    invoke<AgentTeamPackInstallResult>("install_agent_team_pack", {
      projectId,
      pack,
      expectedFingerprint,
      conflictStrategy,
    }),
  exportAgentTeamPack: (projectId: string, groupId: string, path: string) =>
    invoke<AgentTeamPackInspection>("export_agent_team_pack", {
      projectId,
      groupId,
      path,
    }),
  exportAgentTeamPackDraft: (path: string, pack: AgentTeamPackDraft) =>
    invoke<AgentTeamPackInspection>("export_agent_team_pack_draft", {
      path,
      pack,
    }),
  createAgentGroup: (projectId: string, draft: AgentGroupDraft) =>
    invoke<AgentGroup>("create_agent_group", { projectId, draft }),
  updateAgentGroup: (
    projectId: string,
    groupId: string,
    expectedRevision: number,
    draft: AgentGroupDraft,
  ) =>
    invoke<AgentGroup>("update_agent_group", {
      projectId,
      groupId,
      expectedRevision,
      draft,
    }),
  duplicateAgentGroup: (groupId: string, name?: string) =>
    invoke<AgentGroup>("duplicate_agent_group", { groupId, name }),
  archiveAgentGroup: (groupId: string) =>
    invoke<AgentGroup>("archive_agent_group", { groupId }),
  deleteAgentGroup: (groupId: string) =>
    invoke<void>("delete_agent_group", { groupId }),
  previewAgentGroupApplication: (projectId: string, groupId: string) =>
    invoke<AgentGroupApplicationPreview>("preview_agent_group_application", {
      projectId,
      groupId,
    }),
  applyAgentGroup: (
    projectId: string,
    groupId: string,
    previewFingerprint: string,
  ) =>
    invoke<Project>("apply_agent_group", {
      projectId,
      groupId,
      previewFingerprint,
    }),
  previewProjectConnectionRemoval: (
    projectId: string,
    kind: "team" | "agent" | "skill",
    id: string,
    name: string,
    includeExistingAgentFiles = false,
  ) =>
    invoke<ConnectionRemovalPreview>("preview_project_connection_removal", {
      projectId,
      kind,
      id,
      name,
      includeExistingAgentFiles,
    }),
  removeProjectConnection: (
    projectId: string,
    kind: "team" | "agent" | "skill",
    id: string,
    name: string,
    fingerprint: string,
    includeExistingAgentFiles = false,
  ) =>
    invoke<Project>("remove_project_connection", {
      projectId,
      kind,
      id,
      name,
      includeExistingAgentFiles,
      fingerprint,
    }),
  inspectProjectSetup: (projectId: string) =>
    invoke<ProjectSetupInventory>("inspect_project_setup", { projectId }),
  getCreatorPrompts: (projectId: string) =>
    invoke<CreatorPrompts>("get_creator_prompts", { projectId }),
  saveCreatorPrompt: (
    projectId: string,
    kind: "agent" | "skill" | "product-review" | "team",
    prompt: string,
  ) =>
    invoke<CreatorPrompts>("save_creator_prompt", {
      projectId,
      kind,
      prompt,
    }),
  resetCreatorPrompt: (
    projectId: string,
    kind: "agent" | "skill" | "product-review" | "team",
  ) => invoke<CreatorPrompts>("reset_creator_prompt", { projectId, kind }),
  createProjectDefinition: (projectId: string, draft: ProjectDefinitionDraft) =>
    invoke<ProjectSkillMutationResult>("create_project_definition", {
      projectId,
      ...draft,
    }),
  saveProjectDefinition: (
    projectId: string,
    kind: string,
    relativePath: string,
    contents: string,
  ) =>
    invoke<ProjectSkillMutationResult>("save_project_definition", {
      projectId,
      kind,
      relativePath,
      contents,
    }),
  unlinkProjectAgentDefinition: (projectId: string, relativePath: string) =>
    invoke<ProjectSkillMutationResult>("unlink_project_agent_definition", {
      projectId,
      relativePath,
    }),
  deleteProjectAgent: (projectId: string, relativePath: string) =>
    invoke<ProjectSkillMutationResult>("delete_project_agent", {
      projectId,
      relativePath,
    }),
  moveProjectAgentToLibrary: (projectId: string, relativePath: string) =>
    invoke<ProjectSkillMutationResult>("move_project_agent_to_library", {
      projectId,
      relativePath,
    }),
  scanSkillLibrary: (
    projectId: string,
    scanRoots: string[],
    persistRoots = true,
  ) =>
    invoke<LibraryInventory>("scan_skill_library", {
      projectId,
      scanRoots,
      persistRoots,
    }),
  importLibraryItem: (
    projectId: string,
    scanRoots: string[],
    sourcePath: string,
    expectedFingerprint: string,
    replace: boolean,
  ) =>
    invoke<LibraryImportResult>("import_library_item", {
      projectId,
      scanRoots,
      sourcePath,
      expectedFingerprint,
      replace,
    }),
  copyLibraryItemToManaged: (
    projectId: string,
    scanRoots: string[],
    sourcePath: string,
    expectedFingerprint: string,
  ) =>
    invoke<LibraryDefinitionMutationResult>("copy_library_item_to_managed", {
      projectId,
      scanRoots,
      sourcePath,
      expectedFingerprint,
    }),
  saveManagedLibraryDefinition: (
    projectId: string,
    kind: string,
    sourcePath: string,
    expectedFingerprint: string,
    contents: string,
  ) =>
    invoke<LibraryDefinitionMutationResult>("save_managed_library_definition", {
      projectId,
      kind,
      sourcePath,
      expectedFingerprint,
      contents,
    }),
  createManagedSkill: (
    projectId: string,
    name: string,
    contents: string,
    linkToProject: boolean,
  ) =>
    invoke<SkillCreationResult>("create_managed_skill", {
      projectId,
      name,
      contents,
      linkToProject,
    }),
  duplicateManagedSkill: (
    projectId: string,
    sourcePath: string,
    expectedFingerprint: string,
  ) =>
    invoke<LibraryDefinitionMutationResult>("duplicate_managed_skill", {
      projectId,
      sourcePath,
      expectedFingerprint,
    }),
  deleteManagedSkill: (
    projectId: string,
    sourcePath: string,
    expectedFingerprint: string,
  ) =>
    invoke<LibraryDefinitionMutationResult>("delete_managed_skill", {
      projectId,
      sourcePath,
      expectedFingerprint,
    }),
  linkLibrarySkill: (
    projectId: string,
    sourcePath: string,
    expectedFingerprint: string,
  ) =>
    invoke<ProjectSkillMutationResult>("link_library_skill", {
      projectId,
      sourcePath,
      expectedFingerprint,
    }),
  unlinkLibrarySkill: (projectId: string, relativePath: string) =>
    invoke<ProjectSkillMutationResult>("unlink_library_skill", {
      projectId,
      relativePath,
    }),
  saveProjectSkill: (
    projectId: string,
    relativePath: string,
    contents: string,
  ) =>
    invoke<ProjectSkillMutationResult>("save_project_skill", {
      projectId,
      relativePath,
      contents,
    }),
  deleteProjectSkill: (projectId: string, relativePath: string) =>
    invoke<ProjectSkillMutationResult>("delete_project_skill", {
      projectId,
      relativePath,
    }),
  moveProjectSkillToGlobal: (projectId: string, relativePath: string) =>
    invoke<ProjectSkillMutationResult>("move_project_skill_to_global", {
      projectId,
      relativePath,
    }),
  materializeLinkedProjectSkill: (projectId: string, relativePath: string) =>
    invoke<ProjectSkillMutationResult>("materialize_linked_project_skill", {
      projectId,
      relativePath,
    }),
  listBundledSkills: (projectId: string) =>
    invoke<BundledSkill[]>("list_bundled_skills", { projectId }),
  installBundledSkill: (
    projectId: string,
    skillName: string,
    expectedFingerprint: string,
    replace: boolean,
  ) =>
    invoke<ProjectSkillMutationResult>("install_bundled_skill", {
      projectId,
      skillName,
      expectedFingerprint,
      replace,
    }),
  removeBundledSkill: (
    projectId: string,
    skillName: string,
    expectedFingerprint: string,
  ) =>
    invoke<ProjectSkillMutationResult>("remove_bundled_skill", {
      projectId,
      skillName,
      expectedFingerprint,
    }),
  listAgentProfiles: (projectId: string) =>
    invoke<AgentProfile[]>("list_agent_profiles", { projectId }),
  listAgentLibrary: (projectId: string) =>
    invoke<AgentLibraryEntry[]>("list_agent_library", { projectId }),
  copyAgentProfileToProject: (
    projectId: string,
    profileId: string,
    replace: boolean,
    expectedFingerprint?: string | null,
    expectedRevision?: number | null,
  ) =>
    invoke<ProjectSkillMutationResult>("copy_agent_profile_to_project", {
      projectId,
      profileId,
      replace,
      expectedFingerprint,
      expectedRevision,
    }),
  materializeLinkedProjectAgent: (projectId: string, profileId: string) =>
    invoke<ProjectSkillMutationResult>("materialize_linked_project_agent", {
      projectId,
      profileId,
    }),
  updateAgentProfile: (
    profileId: string,
    configuration: Omit<
      Pick<
        AgentProfile,
        | "name"
        | "description"
        | "instructions"
        | "additionalInstructions"
        | "sandboxMode"
        | "contextFileLimit"
        | "contextTokenBudget"
        | "runSeconds"
        | "toolCallLimit"
        | "defaultExecutionTarget"
      >,
      "defaultExecutionTarget"
    > & { defaultExecutionTarget: AgentExecutionTarget },
  ) =>
    invoke<AgentProfile>("update_agent_profile", {
      profileId,
      ...configuration,
    }),
  createAgentProfile: (
    projectId: string,
    configuration: Omit<
      Pick<
        AgentProfile,
        | "name"
        | "description"
        | "instructions"
        | "sandboxMode"
        | "contextFileLimit"
        | "contextTokenBudget"
        | "runSeconds"
        | "toolCallLimit"
        | "defaultExecutionTarget"
      >,
      "defaultExecutionTarget"
    > & { defaultExecutionTarget: AgentExecutionTarget },
  ) =>
    invoke<AgentProfile>("create_agent_profile", {
      projectId,
      ...configuration,
    }),
  resetAgentProfile: (profileId: string) =>
    invoke<AgentProfile>("reset_agent_profile", { profileId }),
  setAgentExecutionTarget: (
    profileId: string,
    executionTarget: AgentExecutionTarget,
  ) =>
    invoke<AgentProfile>("set_agent_execution_target", {
      profileId,
      executionTarget,
    }),
  setAgentProfileState: (
    profileId: string,
    profileState: "active" | "archived",
  ) =>
    invoke<AgentProfile>("set_agent_profile_state", {
      profileId,
      profileState,
    }),
  deleteAgentProfile: (profileId: string) =>
    invoke<void>("delete_agent_profile", { profileId }),
  requestProfileProposal: (input: {
    projectId: string;
    profileId: string | null;
    baseRevision: number | null;
    draftFingerprint: string;
    name: string;
    description: string;
    instructions: string;
    changeRequest: string;
  }) => invoke<DefinitionProposal>("request_profile_proposal", input),
  requestCreatorPromptProposal: (input: {
    projectId: string;
    kind: "agent" | "skill" | "product-review" | "team";
    draftFingerprint: string;
    contents: string;
    changeRequest: string;
  }) => invoke<DefinitionProposal>("request_creator_prompt_proposal", input),
  requestProjectDefinitionProposal: (input: {
    projectId: string;
    kind: string;
    relativePath: string;
    draftFingerprint: string;
    contents: string;
    changeRequest: string;
  }) =>
    invoke<DefinitionProposal>("request_project_definition_proposal", input),
  requestManagedLibraryDefinitionProposal: (input: {
    projectId: string;
    kind: string;
    sourcePath: string;
    expectedFingerprint: string;
    draftFingerprint: string;
    contents: string;
    changeRequest: string;
  }) =>
    invoke<DefinitionProposal>(
      "request_managed_library_definition_proposal",
      input,
    ),
  requestNewSkillProposal: (input: {
    projectId: string;
    brief: string;
    draftFingerprint: string;
  }) => invoke<DefinitionProposal>("request_new_skill_proposal", input),
  setDefinitionProposalState: (
    proposalId: string,
    proposalState: "used" | "rejected",
  ) =>
    invoke<void>("set_definition_proposal_state", {
      proposalId,
      proposalState,
    }),
  listAskCodexHistory: () =>
    invoke<AskCodexHistorySummary[]>("list_ask_codex_history"),
  moveAskCodexHistory: (
    historyId: string,
    expectedProjectId: string,
    destinationProjectId: string,
  ) =>
    invoke<AskCodexHistoryEntry>("move_ask_codex_history", {
      historyId,
      expectedProjectId,
      destinationProjectId,
    }),
  getAskCodexHistory: (historyId: string) =>
    invoke<AskCodexHistoryEntry>("get_ask_codex_history", { historyId }),
  inspectGitHubSource: (
    projectId: string,
    repositoryUrl: string,
    requestedRef: string,
    selectedPath: string,
  ) =>
    invoke<GitHubSourceInspection>("inspect_github_source", {
      projectId,
      repositoryUrl,
      requestedRef,
      selectedPath,
    }),
  listGitHubSources: (projectId: string) =>
    invoke<GitHubSourceInspection[]>("list_github_sources", { projectId }),
  getGitHubSourceItemDetail: (
    projectId: string,
    sourceId: string,
    itemId: string,
  ) =>
    invoke<GitHubSourceItemDetail>("get_github_source_item_detail", {
      projectId,
      sourceId,
      itemId,
    }),
  reviewGitHubSourceItems: (sourceId: string, itemIds: string[]) =>
    invoke<GitHubSourceInspection>("review_github_source_items", {
      sourceId,
      itemIds,
    }),
  importGitHubSourceItem: (
    projectId: string,
    sourceId: string,
    itemId: string,
    replace: boolean,
  ) =>
    invoke<LibraryImportResult>("import_github_source_item", {
      projectId,
      sourceId,
      itemId,
      replace,
    }),
  requestGitHubSourceAiReview: (
    sourceId: string,
    projectId: string,
    itemIds: string[],
  ) =>
    invoke<GitHubSourceInspection>("request_github_source_ai_review", {
      sourceId,
      projectId,
      itemIds,
    }),
  setDefaultAgentProfile: (projectId: string, profileId: string) =>
    invoke<AgentProfile>("set_default_agent_profile", {
      projectId,
      profileId,
    }),
  setAgentProfileLink: (
    projectId: string,
    profileId: string,
    linked: boolean,
  ) =>
    invoke<void>("set_agent_profile_link", {
      projectId,
      profileId,
      linked,
    }),
  listSessions: (projectId: string) =>
    invoke<AgentSession[]>("list_sessions", { projectId }),
  setSessionApprovalMode: (
    sessionId: string,
    approvalMode: "manual" | "auto_safe",
  ) =>
    invoke<AgentSession>("set_session_approval_mode", {
      sessionId,
      approvalMode,
    }),
  moveSession: (
    sessionId: string,
    expectedProjectId: string,
    destinationProjectId: string,
  ) =>
    invoke<AgentSession>("move_session", {
      sessionId,
      expectedProjectId,
      destinationProjectId,
    }),
  setSessionArchived: (sessionId: string, archived: boolean) =>
    invoke<AgentSession>("set_session_archived", { sessionId, archived }),
  deleteSession: (sessionId: string) =>
    invoke<void>("delete_session", { sessionId }),
  startProjectTerminal: (projectId: string, environmentId?: string | null) =>
    invoke<TerminalSessionInfo>("start_project_terminal", {
      projectId,
      environmentId,
    }),
  writeProjectTerminal: (sessionId: string, data: string) =>
    invoke<void>("write_project_terminal", { sessionId, data }),
  resizeProjectTerminal: (sessionId: string, rows: number, cols: number) =>
    invoke<void>("resize_project_terminal", { sessionId, rows, cols }),
  stopProjectTerminal: (sessionId: string) =>
    invoke<void>("stop_project_terminal", { sessionId }),
  listWorkflowTemplates: (projectId: string) =>
    invoke<WorkflowTemplate[]>("list_workflow_templates", { projectId }),
  startCollaboration: (request: StartCollaborationRequest) =>
    invoke<CollaborationRun>("start_collaboration", { request }),
  listCollaborationRuns: (projectId: string) =>
    invoke<CollaborationRun[]>("list_collaboration_runs", { projectId }),
  listDiscussionSummaries: (projectId: string) =>
    invoke<DiscussionSummary[]>("list_discussion_summaries", { projectId }),
  getCollaborationRun: (runId: string) =>
    invoke<CollaborationRun>("get_collaboration_run", { runId }),
  renameDiscussion: (runId: string, title: string) =>
    invoke<CollaborationRun>("rename_discussion", { runId, title }),
  listFollowUpInputCandidates: (runId: string) =>
    invoke<FollowUpInputCandidate[]>("list_follow_up_input_candidates", {
      runId,
    }),
  selectCollaborationFinalizer: (runId: string, participantId: string) =>
    invoke<CollaborationRun>("select_collaboration_finalizer", {
      runId,
      participantId,
    }),
  selectCollaborationWriter: (runId: string, participantId: string) =>
    invoke<CollaborationRun>("select_collaboration_writer", {
      runId,
      participantId,
    }),
  retryCollaborationParticipant: (runId: string, participantId: string) =>
    invoke<CollaborationRun>("retry_collaboration_participant", {
      runId,
      participantId,
    }),
  listDeliveryWorkflows: (projectId: string) =>
    invoke<DeliveryWorkflow[]>("list_delivery_workflows", { projectId }),
  createDeliveryWorkflow: (
    projectId: string,
    objective: string,
    retryLimit: number,
    environmentId?: string | null,
  ) =>
    invoke<DeliveryWorkflow>("create_delivery_workflow", {
      projectId,
      objective,
      retryLimit,
      environmentId,
    }),
  prepareWorkflowStep: (stepId: string) =>
    invoke<WorkflowStepLaunch>("prepare_workflow_step", { stepId }),
  startWorkflowStepSession: (stepId: string) =>
    invoke<RuntimeSession>("start_workflow_step_session", { stepId }),
  attachWorkflowRun: (stepId: string, runId: string) =>
    invoke<DeliveryWorkflow>("attach_workflow_run", { stepId, runId }),
  approveWorkflowCheckpoint: (stepId: string, handoffNote: string) =>
    invoke<DeliveryWorkflow>("approve_workflow_checkpoint", {
      stepId,
      handoffNote,
    }),
  setWorkflowStepAutoContinue: (stepId: string, enabled: boolean) =>
    invoke<DeliveryWorkflow>("set_workflow_step_auto_continue", {
      stepId,
      enabled,
    }),
  autoContinueWorkflowSession: (sessionId: string) =>
    invoke<DeliveryWorkflow | null>("auto_continue_workflow_session", {
      sessionId,
    }),
  retryWorkflowStep: (stepId: string) =>
    invoke<DeliveryWorkflow>("retry_workflow_step", { stepId }),
  cancelDeliveryWorkflow: (workflowId: string) =>
    invoke<DeliveryWorkflow>("cancel_delivery_workflow", { workflowId }),
  deleteDeliveryWorkflow: (workflowId: string) =>
    invoke<void>("delete_delivery_workflow", { workflowId }),
  listScheduledWorkflows: (projectId: string) =>
    invoke<ScheduledWorkflow[]>("list_scheduled_workflows", { projectId }),
  createScheduledWorkflow: (
    projectId: string,
    input: {
      name: string;
      objective: string;
      retryLimit: number;
      approvalPolicy?: "manual" | "yolo";
      triggerKind: ScheduleTriggerKind;
      scheduledAt?: string;
      intervalMinutes?: number;
      dependsOnScheduleId?: string;
      environmentId?: string;
    },
  ) =>
    invoke<ScheduledWorkflow>("create_scheduled_workflow", {
      projectId,
      ...input,
    }),
  setScheduledWorkflowState: (
    scheduleId: string,
    scheduleState: "active" | "paused",
  ) =>
    invoke<ScheduledWorkflow>("set_scheduled_workflow_state", {
      scheduleId,
      scheduleState,
    }),
  enqueueScheduledWorkflowNow: (scheduleId: string) =>
    invoke<ScheduledWorkflow>("enqueue_scheduled_workflow_now", {
      scheduleId,
    }),
  skipScheduledWorkflowRun: (scheduledRunId: string) =>
    invoke<ScheduledWorkflowRun>("skip_scheduled_workflow_run", {
      scheduledRunId,
    }),
  dispatchScheduledWorkflowRun: (scheduledRunId: string) =>
    invoke<SchedulerDispatch>("dispatch_scheduled_workflow_run", {
      scheduledRunId,
    }),
  refreshScheduler: (projectId: string) =>
    invoke<ScheduledWorkflow[]>("refresh_scheduler", { projectId }),
  listRuns: (sessionId: string) =>
    invoke<TaskRun[]>("list_runs", { sessionId }),
  listSessionCompressions: (sessionId: string) =>
    invoke<ConversationCompression[]>("list_session_compressions", {
      sessionId,
    }),
  getRunHistory: (runId: string) =>
    invoke<RunHistory>("get_run_history", { runId }),
  getSessionHistoryPage: (
    sessionId: string,
    beforeRunId: string | null = null,
    limit = 20,
  ) =>
    invoke<SessionHistoryPage>("get_session_history_page", {
      sessionId,
      beforeRunId,
      limit,
    }),
  listProjectDecisions: (projectId: string) =>
    invoke<ProjectDecision[]>("list_project_decisions", { projectId }),
  createProjectDecision: (
    projectId: string,
    category: DecisionCategory,
    summary: string,
  ) =>
    invoke<ProjectDecision>("create_project_decision", {
      projectId,
      category,
      summary,
    }),
  updateProjectDecision: (
    decisionId: string,
    category: DecisionCategory,
    summary: string,
  ) =>
    invoke<ProjectDecision>("update_project_decision", {
      decisionId,
      category,
      summary,
    }),
  setProjectDecisionState: (
    decisionId: string,
    decisionState: "active" | "archived",
  ) =>
    invoke<ProjectDecision>("set_project_decision_state", {
      decisionId,
      decisionState,
    }),
  previewContext: (
    projectId: string,
    prompt: string,
    profileId?: string,
    environmentId?: string | null,
  ) =>
    invoke<ContextSelection>("preview_context", {
      projectId,
      prompt,
      profileId,
      environmentId,
    }),
  previewRunPlan: (
    sessionId: string,
    prompt: string,
    attachmentPaths: string[] = [],
    overrideTier: RoutingTier | null = null,
    checkSkills = true,
    excludedSkillNames: string[] = [],
  ) =>
    invoke<RunPlanPreview>("preview_run_plan", {
      sessionId,
      prompt,
      attachmentPaths,
      overrideTier,
      checkSkills,
      excludedSkillNames,
    }),
  getEfficiencyReceipts: (
    projectId: string,
    sessionId: string,
    runId: string | null,
  ) =>
    invoke<EfficiencyReceipts>("get_efficiency_receipts", {
      projectId,
      sessionId,
      runId,
    }),
  refreshContextIndex: (
    projectId: string,
    prompt: string,
    profileId?: string,
    environmentId?: string | null,
  ) =>
    invoke<ContextSelection>("refresh_context_index", {
      projectId,
      prompt,
      profileId,
      environmentId,
    }),
  startSession: (
    projectId: string,
    profileId: string,
    executionTarget: AgentExecutionTarget | null = null,
    environmentId: string | null = null,
    approvalMode: "manual" | "auto_safe" = "manual",
  ) =>
    invoke<RuntimeSession>("start_agent_session", {
      projectId,
      profileId,
      executionTarget,
      environmentId,
      approvalMode,
    }),
  resumeSession: (sessionId: string) =>
    invoke<RuntimeSession>("resume_session", { sessionId }),
  branchConversation: (
    sessionId: string,
    throughRunId: string,
    providerTurnId: string,
  ) =>
    invoke<RuntimeSession>("branch_conversation", {
      sessionId,
      throughRunId,
      providerTurnId,
    }),
  prepareTaskAttachments: (paths: string[]) =>
    invoke<TaskAttachment[]>("prepare_task_attachments", { paths }),
  sendTask: (
    sessionId: string,
    prompt: string,
    attachmentPaths: string[] = [],
    overrideTier: RoutingTier | null = null,
    checkSkills = true,
    selectedSkillNames: string[] = [],
    webResearchMode: "disabled" | "live" = "disabled",
  ) =>
    invoke<TaskDispatch>("send_task", {
      sessionId,
      prompt,
      attachmentPaths,
      overrideTier,
      checkSkills,
      selectedSkillNames,
      webResearchMode,
    }),
  compactSessionContext: (sessionId: string) =>
    invoke<ConversationCompression>("compact_session_context", { sessionId }),
  cancelRun: (sessionId: string) => invoke<void>("cancel_run", { sessionId }),
  sendTeamTask: (
    sessionId: string,
    prompt: string,
    templateId: TeamRunTemplateId,
    agentNames: string[],
    attachmentPaths: string[] = [],
    overrideTier: RoutingTier | null = null,
    checkSkills = true,
    selectedSkillNames: string[] = [],
  ) =>
    invoke<TaskDispatch>("send_team_task", {
      sessionId,
      prompt,
      templateId,
      agentNames,
      attachmentPaths,
      overrideTier,
      checkSkills,
      selectedSkillNames,
    }),
  respondToApproval: (
    sessionId: string,
    runId: string,
    requestId: string | number,
    decision: "accept" | "decline",
    resolutionSource: "manual_ui" | "auto_safe" = "manual_ui",
  ) =>
    invoke<void>("respond_to_approval", {
      sessionId,
      runId,
      requestId,
      decision,
      resolutionSource,
    }),
};

export function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return "The operation could not be completed.";
}
