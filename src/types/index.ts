export type NavPage = "projects" | "runtime" | "environments" | "settings";

export interface ProjectEnvRequirement {
  runtime: string;
  versionConstraint: string | null;
  source: string;
}

export interface ProjectTask {
  id: string;
  projectId: string;
  name: string;
  taskType: string;
  command: string;
  workDir: string;
  port: number | null;
  envVars: Record<string, string>;
  envFile: string;
  autoOpenBrowser: boolean;
  sortOrder: number;
}

export interface ProjectTaskInput {
  id?: string | null;
  name: string;
  taskType: string;
  command: string;
  workDir?: string;
  port?: number | null;
  envVars?: Record<string, string>;
  envFile?: string;
  autoOpenBrowser?: boolean;
  sortOrder?: number;
}

export interface Project {
  id: string;
  name: string;
  description: string;
  icon: string;
  path: string;
  projectType: string;
  techStack: string[];
  packageManager: string | null;
  category: string;
  tags: string[];
  isFavorite: boolean;
  startCommand: string;
  workDir: string;
  defaultPort: number | null;
  envVars: Record<string, string>;
  envFile: string;
  localUrl: string;
  buildCommand: string;
  buildWorkDir: string;
  buildOutputDir: string;
  buildEnvVars: Record<string, string>;
  defaultEditor: string;
  defaultBrowser: string;
  editorOpenMode: string;
  requiredRuntimes: ProjectEnvRequirement[];
  tasks: ProjectTask[];
  pathExists: boolean;
  lastOpenedAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface ProjectInput {
  name: string;
  description?: string;
  icon?: string;
  path: string;
  projectType: string;
  techStack?: string[];
  packageManager?: string | null;
  category?: string;
  tags?: string[];
  isFavorite?: boolean;
  startCommand?: string;
  workDir?: string;
  defaultPort?: number | null;
  envVars?: Record<string, string>;
  envFile?: string;
  localUrl?: string;
  buildCommand?: string;
  buildWorkDir?: string;
  buildOutputDir?: string;
  buildEnvVars?: Record<string, string>;
  defaultEditor?: string;
  defaultBrowser?: string;
  editorOpenMode?: string;
  requiredRuntimes?: ProjectEnvRequirement[];
  tasks?: ProjectTaskInput[];
}

export interface CommandPreset {
  label: string;
  command: string;
  source: string;
  port: number | null;
}

export interface DetectedProjectConfig {
  name: string;
  path: string;
  projectType: string;
  techStack: string[];
  packageManager: string | null;
  startCommand: string;
  buildCommand: string;
  buildOutputDir: string;
  defaultPort: number | null;
  portSource: string | null;
  localUrl: string;
  envFile: string;
  requiredRuntimes: ProjectEnvRequirement[];
  suggestedTasks: ProjectTaskInput[];
  suggestedStartCommands: CommandPreset[];
  suggestedBuildCommands: CommandPreset[];
  detectedFiles: string[];
  confidenceNote: string;
}

export interface ScannedProjectCandidate {
  name: string;
  path: string;
  projectType: string;
  techStack: string[];
  packageManager: string | null;
  alreadyAdded: boolean;
}

export interface EnvironmentInstallGuide {
  recommendedVersion: string;
  officialUrl: string;
  installSource: string;
  platformNote: string;
  suggestedCommand: string | null;
  requiresAdmin: boolean;
  autoInstallSupported: boolean;
  operationPlan: string[];
}

export interface EnvironmentInfo {
  id: string;
  name: string;
  category: string;
  phase: number;
  installed: boolean;
  version: string | null;
  executablePath: string | null;
  healthy: boolean;
  multipleVersions: boolean;
  detectedPaths: string[];
  pathConfigured: boolean;
  details: string;
  checkedAt: string;
  installGuide: EnvironmentInstallGuide;
}

export interface ProjectEnvCheckItem {
  runtime: string;
  required: string | null;
  installedVersion: string | null;
  source: string;
  status: "satisfied" | "missing" | "incompatible" | "unknown";
  message: string;
}

export interface ProjectEnvCompatibility {
  projectId: string;
  projectName: string;
  overallStatus: "satisfied" | "missing" | "incompatible" | "unknown";
  checks: ProjectEnvCheckItem[];
}

export interface RuntimeSession {
  id: string;
  projectId: string;
  projectName: string;
  taskId: string | null;
  taskName: string;
  command: string;
  workDir: string;
  pid: number | null;
  port: number | null;
  detectedUrl: string | null;
  status: "starting" | "running" | "stopping" | "stopped" | "failed" | "stale";
  exitCode: number | null;
  logFilePath: string;
  startedAt: string;
  stoppedAt: string | null;
}

export interface StartProjectRequest {
  projectId: string;
  taskId?: string | null;
  commandOverride?: string | null;
  workDirOverride?: string | null;
  portOverride?: number | null;
  envOverrides?: Record<string, string> | null;
  autoOpenBrowser?: boolean | null;
}

export interface PortProcessInfo {
  pid: number;
  processName: string;
  address: string;
  managedByBaseone: boolean;
}

export interface PortStatus {
  port: number;
  inUse: boolean;
  processes: PortProcessInfo[];
}

export interface RuntimeLogLine {
  seq: number;
  timestamp: string;
  stream: "stdout" | "stderr" | "system" | string;
  line: string;
}

export interface RuntimeLogEvent {
  sessionId: string;
  projectId: string;
  entry: RuntimeLogLine;
}

export interface RuntimeStatusEvent {
  session: RuntimeSession;
}

export interface PreFlightCheckResult {
  ok: boolean;
  portStatus: PortStatus | null;
  envWarnings: string[];
  errors: string[];
}

export interface SessionMetrics {
  sessionId: string;
  pid: number;
  processCount: number;
  cpuPercent: number;
  memoryBytes: number;
}

export interface BuildOutputStats {
  outputDir: string;
  resolvedPath: string;
  exists: boolean;
  fileCount: number;
  totalSizeBytes: number;
}

export interface BuildRecord {
  id: string;
  projectId: string;
  projectName: string;
  command: string;
  workDir: string;
  outputDir: string;
  resolvedOutputPath: string;
  status: "running" | "success" | "failed" | "cancelled";
  exitCode: number | null;
  durationMs: number | null;
  outputExists: boolean;
  outputFileCount: number;
  outputSizeBytes: number;
  logFilePath: string;
  startedAt: string;
  finishedAt: string | null;
}

export interface StartBuildRequest {
  projectId: string;
  commandOverride?: string | null;
  workDirOverride?: string | null;
  outputDirOverride?: string | null;
  envOverrides?: Record<string, string> | null;
}

export interface BuildLogEvent {
  buildId: string;
  projectId: string;
  seq: number;
  timestamp: string;
  stream: string;
  line: string;
}

export interface BuildStatusEvent {
  record: BuildRecord;
}

export type ResolvedLanguage = "zh-CN" | "en-US";
export type AppLanguage = "system" | ResolvedLanguage;
export type CloseBehavior = "minimize_to_tray" | "quit";

export interface AppSettings {
  language: AppLanguage;
  theme: "light" | "dark" | "system";
  closeBehavior: CloseBehavior;
  defaultEditor: string;
  defaultBrowser: string;
  scanDepth: number;
  logMaxLinesMemory: number;
  gracefulStopTimeoutMs: number;
  autoOpenBrowserOnStart: boolean;
}

export interface DetectedEditor {
  id: string;
  name: string;
  command: string;
  installed: boolean;
  executablePath: string | null;
}

export interface DatabaseInfo {
  dbPath: string;
  logsDir: string;
  dbSizeBytes: number;
  schemaVersion: number;
  platform: string;
  arch: string;
}

export interface DashboardSummary {
  totalProjects: number;
  runningProjects: number;
  stoppedProjects: number;
  environmentIssues: number;
  activeSessions: RuntimeSession[];
  recentProjects: Project[];
  recentBuilds: BuildRecord[];
}
