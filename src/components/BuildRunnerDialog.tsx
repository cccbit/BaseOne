import { useEffect, useState } from "react";
import {
  CheckCircle2,
  FolderOpen,
  Hammer,
  Loader2,
  Package,
  Square,
  XCircle,
} from "lucide-react";
import { api } from "@/services/api";
import { useAppStore } from "@/stores/useAppStore";
import { useProjectStore } from "@/stores/useProjectStore";
import { useBuildStore } from "@/stores/useBuildStore";
import { useI18n } from "@/i18n";
import type { BuildOutputStats } from "@/types";
import { extractErrorMessage, formatBytes, formatDuration } from "@/utils/format";
import { Badge, Button, Input, ModalDialog } from "@/components/ui/primitives";
import { LogViewer } from "@/components/LogViewer";

export function BuildRunnerDialog() {
  const projectId = useAppStore((s) => s.buildDialogProjectId);
  const closeBuildDialog = useAppStore((s) => s.closeBuildDialog);
  const notify = useAppStore((s) => s.notify);

  const projects = useProjectStore((s) => s.projects);
  const builds = useBuildStore((s) => s.builds);
  const logsByBuild = useBuildStore((s) => s.logsByBuild);
  const fetchBuilds = useBuildStore((s) => s.fetchBuilds);
  const selectBuild = useBuildStore((s) => s.selectBuild);
  const startBuild = useBuildStore((s) => s.startBuild);
  const cancelBuild = useBuildStore((s) => s.cancelBuild);
  const { t, fmt } = useI18n();

  const project = projectId ? projects.find((p) => p.id === projectId) : undefined;
  const [command, setCommand] = useState("");
  const [outputDir, setOutputDir] = useState("dist");
  const [currentBuildId, setCurrentBuildId] = useState<string | null>(null);
  const [outputStats, setOutputStats] = useState<BuildOutputStats | null>(null);
  const [starting, setStarting] = useState(false);

  const latestProjectBuild = project
    ? builds.find((b) => b.id === currentBuildId) ??
      builds.find((b) => b.projectId === project.id) ??
      null
    : null;

  const logs = latestProjectBuild ? logsByBuild[latestProjectBuild.id] ?? [] : [];

  useEffect(() => {
    if (!project) return;
    setCommand(project.buildCommand || "");
    setOutputDir(project.buildOutputDir || "dist");
    setCurrentBuildId(null);
    fetchBuilds(project.id);
    api
      .inspectProjectBuildOutput(project.id, project.buildOutputDir || "dist")
      .then(setOutputStats)
      .catch(() => setOutputStats(null));
  }, [project?.id, fetchBuilds]);

  useEffect(() => {
    if (latestProjectBuild) {
      selectBuild(latestProjectBuild.id);
    }
  }, [latestProjectBuild?.id, selectBuild]);

  useEffect(() => {
    if (project && latestProjectBuild && latestProjectBuild.status !== "running") {
      api
        .inspectProjectBuildOutput(project.id, latestProjectBuild.outputDir)
        .then(setOutputStats)
        .catch(() => {});
    }
  }, [project?.id, latestProjectBuild?.status, latestProjectBuild?.finishedAt]);

  const handleRunBuild = async () => {
    if (!project) return;
    if (!command.trim()) {
      notify("warning", t.build.needBuildCmd, t.build.needBuildCmdDesc);
      return;
    }
    setStarting(true);
    try {
      const rec = await startBuild({
        projectId: project.id,
        commandOverride: command.trim(),
        outputDirOverride: outputDir.trim() || "dist",
      });
      setCurrentBuildId(rec.id);
      notify(
        "info",
        t.build.buildStartedTitle,
        fmt(t.build.buildStartedDesc, { name: project.name })
      );
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    } finally {
      setStarting(false);
    }
  };

  const handleExportLogs = async () => {
    if (!latestProjectBuild) return;
    try {
      const dest = await api.pickSaveFile(
        t.logViewer.exportTitle,
        `build-${latestProjectBuild.projectName}.log`,
        [{ name: "Log", extensions: ["log", "txt"] }]
      );
      if (!dest) return;
      const count = await api.exportBuildLogs(latestProjectBuild.id, dest);
      notify(
        "success",
        t.build.logsExported,
        fmt(t.build.logsExportedDesc, { count, dest })
      );
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    }
  };

  const isRunning = latestProjectBuild?.status === "running";

  return (
    <ModalDialog
      open={!!project}
      onClose={closeBuildDialog}
      title={project ? `${t.common.build} · ${project.name}` : t.common.build}
      widthClass="w-[min(780px,calc(100vw-32px))]"
      footer={
        <>
          {outputStats?.exists && (
            <Button
              size="sm"
              variant="secondary"
              onClick={() =>
                api
                  .openDirectoryPath(outputStats.resolvedPath)
                  .catch((e) => notify("error", t.common.failed, extractErrorMessage(e)))
              }
            >
              <FolderOpen className="h-3.5 w-3.5" /> {t.build.openOutputDir}
            </Button>
          )}
          <Button size="sm" variant="secondary" onClick={closeBuildDialog}>
            {t.common.close}
          </Button>
          {isRunning ? (
            <Button
              size="sm"
              variant="dangerSolid"
              onClick={() =>
                latestProjectBuild &&
                cancelBuild(latestProjectBuild.id).then(() =>
                  notify("info", t.build.cancelRequested)
                )
              }
            >
              <Square className="h-3.5 w-3.5" /> {t.common.cancel}
            </Button>
          ) : (
            <Button size="sm" variant="primary" disabled={starting} onClick={handleRunBuild}>
              <Hammer className="h-3.5 w-3.5" />
              {starting ? t.common.starting : t.build.runBuild}
            </Button>
          )}
        </>
      }
    >
      {project && (
        <div className="space-y-4">
          {/* Build Command & Output Dir */}
          <div className="grid grid-cols-12 gap-3">
            <div className="col-span-8">
              <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
                {t.build.buildCommand}
              </label>
              <Input
                value={command}
                onChange={(e) => setCommand(e.target.value)}
                placeholder="pnpm build / npm run build"
                className="h-9 font-mono-code text-xs"
              />
            </div>
            <div className="col-span-4">
              <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
                {t.build.outputDir}
              </label>
              <Input
                value={outputDir}
                onChange={(e) => setOutputDir(e.target.value)}
                placeholder="dist / build / out"
                className="h-9 font-mono-code text-xs"
              />
            </div>
          </div>

          {/* Status & Output Artifact Summary */}
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-2xl bg-[var(--bg-surface-subtle)] px-4 py-2.5 text-xs">
            <div className="flex flex-wrap items-center gap-2 min-w-0">
              {latestProjectBuild ? (
                <>
                  {latestProjectBuild.status === "success" ? (
                    <CheckCircle2 className="h-4 w-4 text-[var(--status-success)] shrink-0" />
                  ) : latestProjectBuild.status === "failed" ? (
                    <XCircle className="h-4 w-4 text-[var(--status-danger)] shrink-0" />
                  ) : latestProjectBuild.status === "running" ? (
                    <Loader2 className="h-4 w-4 text-[var(--brand)] animate-spin shrink-0" />
                  ) : (
                    <Package className="h-4 w-4 text-[var(--text-muted)] shrink-0" />
                  )}
                  <Badge
                    variant={
                      latestProjectBuild.status === "success"
                        ? "success"
                        : latestProjectBuild.status === "failed"
                        ? "danger"
                        : latestProjectBuild.status === "running"
                        ? "brand"
                        : "neutral"
                    }
                  >
                    {latestProjectBuild.status === "success"
                      ? t.common.success
                      : latestProjectBuild.status === "failed"
                      ? t.common.failed
                      : latestProjectBuild.status === "running"
                      ? t.build.statusRunning
                      : t.common.cancelled}
                  </Badge>
                  {latestProjectBuild.durationMs != null && (
                    <span className="text-[var(--text-muted)]">
                      {t.build.duration} {formatDuration(latestProjectBuild.durationMs)}
                    </span>
                  )}
                </>
              ) : (
                <span className="text-[var(--text-muted)]">{t.build.emptyHistoryTitle}</span>
              )}
            </div>

            {outputStats && (
              <div className="flex items-center gap-2 text-[11.5px] text-[var(--text-secondary)]">
                <Package className="h-3.5 w-3.5 text-[var(--brand)]" />
                {outputStats.exists ? (
                  <span>
                    {outputStats.outputDir}: {outputStats.fileCount} {t.common.files} ·{" "}
                    {formatBytes(outputStats.totalSizeBytes)}
                  </span>
                ) : (
                  <span className="text-[var(--text-muted)]">{t.build.outputMissing}</span>
                )}
              </div>
            )}
          </div>

          {/* Live Build Logs */}
          <LogViewer
            className="h-[300px]"
            title={fmt(t.build.buildLogTitle, { name: project.name })}
            emptyText={t.build.emptyLogText}
            logs={logs}
            onExport={latestProjectBuild ? handleExportLogs : undefined}
            onCopySuccess={() => notify("info", t.build.logsCopied)}
          />
        </div>
      )}
    </ModalDialog>
  );
}
