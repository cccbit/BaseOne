import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  AppSettings,
  BuildOutputStats,
  BuildRecord,
  DashboardSummary,
  DatabaseInfo,
  DetectedEditor,
  DetectedProjectConfig,
  EnvironmentInfo,
  PortStatus,
  PreFlightCheckResult,
  Project,
  ProjectEnvCompatibility,
  ProjectInput,
  RuntimeLogLine,
  RuntimeSession,
  ScannedProjectCandidate,
  SessionMetrics,
  StartBuildRequest,
  StartProjectRequest,
} from "@/types";

export const api = {
  // Dialog helpers
  async pickDirectory(title = "选择本地项目文件夹"): Promise<string | null> {
    const selected = await open({
      directory: true,
      multiple: false,
      title,
    });
    return typeof selected === "string" ? selected : null;
  },

  async pickFile(
    title: string,
    filters?: { name: string; extensions: string[] }[]
  ): Promise<string | null> {
    const selected = await open({
      directory: false,
      multiple: false,
      title,
      filters,
    });
    return typeof selected === "string" ? selected : null;
  },

  async pickSaveFile(
    title: string,
    defaultPath: string,
    filters?: { name: string; extensions: string[] }[]
  ): Promise<string | null> {
    return save({ title, defaultPath, filters });
  },

  // Projects
  listProjects: () => invoke<Project[]>("list_projects"),
  getProject: (projectId: string) => invoke<Project>("get_project", { projectId }),
  detectProjectDirectory: (path: string) =>
    invoke<DetectedProjectConfig>("detect_project_directory", { path }),
  scanProjectsInDirectory: (rootPath: string, maxDepth?: number) =>
    invoke<ScannedProjectCandidate[]>("scan_projects_in_directory", {
      rootPath,
      maxDepth,
    }),
  createProject: (input: ProjectInput) => invoke<Project>("create_project", { input }),
  updateProject: (projectId: string, input: ProjectInput) =>
    invoke<Project>("update_project", { projectId, input }),
  deleteProject: (projectId: string) => invoke<void>("delete_project", { projectId }),
  toggleProjectFavorite: (projectId: string) =>
    invoke<Project>("toggle_project_favorite", { projectId }),
  relocateProject: (projectId: string, newPath: string) =>
    invoke<Project>("relocate_project", { projectId, newPath }),
  openProjectDirectory: (projectId: string) =>
    invoke<void>("open_project_directory", { projectId }),
  openProjectInEditor: (projectId: string, editorOverride?: string) =>
    invoke<void>("open_project_in_editor", { projectId, editorOverride }),
  openLocalUrl: (url: string, projectId?: string) =>
    invoke<void>("open_local_url", { url, projectId }),
  openDirectoryPath: (path: string) => invoke<void>("open_directory_path", { path }),

  // Environments
  getEnvironments: () => invoke<EnvironmentInfo[]>("get_environments"),
  refreshAllEnvironments: () => invoke<EnvironmentInfo[]>("refresh_all_environments"),
  checkAllProjectsCompatibility: () =>
    invoke<ProjectEnvCompatibility[]>("check_all_projects_compatibility"),

  // Runtime
  preflightStartProject: (req: StartProjectRequest) =>
    invoke<PreFlightCheckResult>("preflight_start_project", { req }),
  startProjectSession: (req: StartProjectRequest) =>
    invoke<RuntimeSession>("start_project_session", { req }),
  stopProjectSession: (sessionId: string) =>
    invoke<RuntimeSession>("stop_project_session", { sessionId }),
  restartProjectSession: (sessionId: string) =>
    invoke<RuntimeSession>("restart_project_session", { sessionId }),
  listRuntimeSessions: (limit = 50) =>
    invoke<RuntimeSession[]>("list_runtime_sessions", { limit }),
  getRuntimeLogs: (sessionId: string, maxLines = 1000) =>
    invoke<RuntimeLogLine[]>("get_runtime_logs", { sessionId, maxLines }),
  clearRuntimeLogs: (sessionId: string) =>
    invoke<void>("clear_runtime_logs", { sessionId }),
  exportRuntimeLogs: (sessionId: string, destPath: string) =>
    invoke<number>("export_runtime_logs", { sessionId, destPath }),
  inspectPortUsage: (port: number) => invoke<PortStatus>("inspect_port_usage", { port }),
  getRuntimeMetrics: () => invoke<SessionMetrics[]>("get_runtime_metrics"),
  clearRuntimeHistory: () => invoke<number>("clear_runtime_history"),
  deleteRuntimeSession: (sessionId: string) =>
    invoke<void>("delete_runtime_session", { sessionId }),

  // Build
  startProjectBuild: (req: StartBuildRequest) =>
    invoke<BuildRecord>("start_project_build", { req }),
  cancelProjectBuild: (buildId: string) =>
    invoke<void>("cancel_project_build", { buildId }),
  listBuildHistory: (projectId?: string, limit = 50) =>
    invoke<BuildRecord[]>("list_build_history", { projectId, limit }),
  getBuildLogs: (buildId: string, maxLines = 1000) =>
    invoke<RuntimeLogLine[]>("get_build_logs", { buildId, maxLines }),
  exportBuildLogs: (buildId: string, destPath: string) =>
    invoke<number>("export_build_logs", { buildId, destPath }),
  inspectProjectBuildOutput: (projectId: string, outputDirOverride?: string) =>
    invoke<BuildOutputStats>("inspect_project_build_output", {
      projectId,
      outputDirOverride,
    }),

  // Settings & Dashboard
  getSettings: () => invoke<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) =>
    invoke<AppSettings>("save_settings", { settings }),
  detectInstalledEditors: () => invoke<DetectedEditor[]>("detect_installed_editors"),
  getDatabaseInfo: () => invoke<DatabaseInfo>("get_database_info"),
  backupDatabase: (targetPath: string) =>
    invoke<string>("backup_database", { targetPath }),
  restoreDatabase: (backupPath: string) =>
    invoke<void>("restore_database", { backupPath }),
  getDashboardSummary: () => invoke<DashboardSummary>("get_dashboard_summary"),
};
