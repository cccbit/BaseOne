import { useEffect, useState } from "react";
import {
  Activity,
  Cpu,
  ExternalLink,
  Layers,
  MemoryStick,
  Network,
  Play,
  RotateCw,
  Search,
  Square,
  Terminal,
  Trash2,
} from "lucide-react";
import { api } from "@/services/api";
import { useRuntimeStore } from "@/stores/useRuntimeStore";
import { useProjectStore } from "@/stores/useProjectStore";
import { useAppStore } from "@/stores/useAppStore";
import { useI18n } from "@/i18n";
import type { PortStatus } from "@/types";
import {
  extractErrorMessage,
  formatBytes,
  formatDateTime,
  formatElapsedSince,
} from "@/utils/format";
import {
  Badge,
  Button,
  Card,
  EmptyState,
  Input,
  Select,
} from "@/components/ui/primitives";
import { LogViewer } from "@/components/LogViewer";

export function RuntimePage() {
  const sessions = useRuntimeStore((s) => s.sessions);
  const activeSessionId = useRuntimeStore((s) => s.activeSessionId);
  const logsBySession = useRuntimeStore((s) => s.logsBySession);
  const metricsBySession = useRuntimeStore((s) => s.metricsBySession);
  const stoppingSessionIds = useRuntimeStore((s) => s.stoppingSessionIds);
  const fetchSessions = useRuntimeStore((s) => s.fetchSessions);
  const selectSession = useRuntimeStore((s) => s.selectSession);
  const startProject = useRuntimeStore((s) => s.startProject);
  const stopSession = useRuntimeStore((s) => s.stopSession);
  const restartSession = useRuntimeStore((s) => s.restartSession);
  const clearLogs = useRuntimeStore((s) => s.clearLogs);
  const clearHistory = useRuntimeStore((s) => s.clearHistory);
  const deleteSession = useRuntimeStore((s) => s.deleteSession);

  const projects = useProjectStore((s) => s.projects);
  const notify = useAppStore((s) => s.notify);
  const { t, fmt } = useI18n();

  const [quickProjectId, setQuickProjectId] = useState("");
  const [quickTaskId, setQuickTaskId] = useState("");
  const [quickPort, setQuickPort] = useState("");
  const [portCheckInput, setPortCheckInput] = useState("5173");
  const [portResult, setPortResult] = useState<PortStatus | null>(null);
  const [checkingPort, setCheckingPort] = useState(false);
  const [clearingHistory, setClearingHistory] = useState(false);
  const [nowTick, setNowTick] = useState(() => Date.now());

  useEffect(() => {
    fetchSessions();
  }, [fetchSessions]);

  useEffect(() => {
    if (!quickProjectId && projects.length > 0) {
      setQuickProjectId(projects[0].id);
      setQuickTaskId(projects[0].tasks[0]?.id ?? "");
      setQuickPort(projects[0].defaultPort ? String(projects[0].defaultPort) : "");
    }
  }, [projects, quickProjectId]);

  const hasRunning = sessions.some(
    (s) => s.status === "running" || s.status === "starting"
  );
  const stoppedHistoryCount = sessions.filter(
    (s) => s.status !== "running" && s.status !== "starting" && s.status !== "stopping"
  ).length;

  useEffect(() => {
    if (!hasRunning) return;
    const timer = window.setInterval(() => setNowTick(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, [hasRunning]);

  const selectedProject = projects.find((p) => p.id === quickProjectId);
  const activeSession = sessions.find((s) => s.id === activeSessionId) ?? null;
  const activeLogs = activeSession ? logsBySession[activeSession.id] ?? [] : [];
  const activeMetrics = activeSession ? metricsBySession[activeSession.id] : undefined;

  const handleQuickStart = async () => {
    if (!selectedProject) return;
    const portNum = quickPort.trim() ? Number(quickPort.trim()) : null;
    try {
      const pre = await api.preflightStartProject({
        projectId: selectedProject.id,
        taskId: quickTaskId || null,
        portOverride: portNum,
      });
      if (!pre.ok) {
        notify("error", t.common.failed, pre.errors.join("; "));
        return;
      }
      if (pre.portStatus?.inUse) {
        setPortResult(pre.portStatus);
        notify(
          "warning",
          fmt(t.projects.portInUseTitle, { port: pre.portStatus.port })
        );
      }
      const sess = await startProject({
        projectId: selectedProject.id,
        taskId: quickTaskId || null,
        portOverride: portNum,
      });
      notify(
        "success",
        t.projects.startedTitle,
        `${sess.projectName} · ${sess.taskName}`
      );
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    }
  };

  const handlePortInspect = async () => {
    const port = Number(portCheckInput.trim());
    if (Number.isNaN(port) || port < 1 || port > 65535) {
      notify("warning", t.runtime.badPort);
      return;
    }
    setCheckingPort(true);
    try {
      const res = await api.inspectPortUsage(port);
      setPortResult(res);
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    } finally {
      setCheckingPort(false);
    }
  };

  const handleClearHistory = async () => {
    if (stoppedHistoryCount === 0) return;
    setClearingHistory(true);
    try {
      const count = await clearHistory();
      notify(
        "success",
        t.runtime.historyCleared,
        fmt(t.runtime.historyClearedDesc, { count })
      );
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    } finally {
      setClearingHistory(false);
    }
  };

  const handleExportLogs = async () => {
    if (!activeSession) return;
    try {
      const dest = await api.pickSaveFile(
        t.logViewer.exportTitle,
        `${activeSession.projectName}-${activeSession.taskName}.log`,
        [{ name: "Log", extensions: ["log", "txt"] }]
      );
      if (!dest) return;
      const count = await api.exportRuntimeLogs(activeSession.id, dest);
      notify(
        "success",
        t.runtime.logsExported,
        fmt(t.runtime.logsExportedDesc, { count, dest })
      );
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    }
  };

  const statusBadge = (status: string) => {
    switch (status) {
      case "running":
        return <Badge variant="success">{t.runtime.statusRunning}</Badge>;
      case "starting":
        return <Badge variant="brand">{t.runtime.statusStarting}</Badge>;
      case "stopping":
        return <Badge variant="warning">{t.runtime.statusStopping}</Badge>;
      case "failed":
        return <Badge variant="danger">{t.runtime.statusFailed}</Badge>;
      case "stale":
        return <Badge variant="warning">{t.runtime.statusStale}</Badge>;
      default:
        return <Badge variant="neutral">{t.runtime.statusStopped}</Badge>;
    }
  };

  return (
    <div className="mx-auto flex h-full w-full max-w-[1800px] flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3 shrink-0">
        <h1 className="text-[22px] font-semibold tracking-tight text-[var(--text-primary)] m-0">
          {t.runtime.title}
        </h1>
      </div>

      {/* Compact Single-Row Control Strip: Launch + Port Check */}
      <Card className="p-4 shrink-0">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex flex-wrap items-center gap-2 flex-1 min-w-[300px]">
            <Select
              value={quickProjectId}
              onChange={(e) => {
                const pid = e.target.value;
                setQuickProjectId(pid);
                const proj = projects.find((p) => p.id === pid);
                setQuickTaskId(proj?.tasks[0]?.id ?? "");
                setQuickPort(proj?.defaultPort ? String(proj.defaultPort) : "");
              }}
              className="h-9 flex-1 min-w-[160px] max-w-[240px] text-xs"
            >
              {projects.length === 0 ? (
                <option value="">{t.runtime.noProjectsOption}</option>
              ) : (
                projects.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name}
                  </option>
                ))
              )}
            </Select>

            {selectedProject && selectedProject.tasks.length > 0 && (
              <Select
                value={quickTaskId}
                onChange={(e) => {
                  setQuickTaskId(e.target.value);
                  const task = selectedProject.tasks.find((x) => x.id === e.target.value);
                  if (task?.port) setQuickPort(String(task.port));
                }}
                className="h-9 w-36 text-xs"
              >
                {selectedProject.tasks.map((task) => (
                  <option key={task.id} value={task.id}>
                    {task.name}
                  </option>
                ))}
              </Select>
            )}

            <Input
              type="number"
              value={quickPort}
              onChange={(e) => setQuickPort(e.target.value)}
              placeholder={t.runtime.portPlaceholder}
              className="h-9 w-24 font-mono-code text-xs"
            />

            <Button
              size="sm"
              variant="primary"
              disabled={!selectedProject}
              onClick={handleQuickStart}
            >
              <Play className="h-3.5 w-3.5" /> {t.common.start}
            </Button>
          </div>

          <div className="flex items-center gap-2">
            <Network className="h-4 w-4 text-[var(--brand)] shrink-0" />
            <Input
              type="number"
              value={portCheckInput}
              onChange={(e) => setPortCheckInput(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && handlePortInspect()}
              placeholder="5173"
              className="h-9 w-24 font-mono-code text-xs"
            />
            <Button
              size="sm"
              variant="secondary"
              onClick={handlePortInspect}
              disabled={checkingPort}
            >
              <Search className="h-3.5 w-3.5" />
              {checkingPort ? t.runtime.checkingPort : t.runtime.checkPortBtn}
            </Button>
            {portResult && (
              <Badge variant={portResult.inUse ? "warning" : "success"}>
                {portResult.inUse
                  ? fmt(t.runtime.portInUse, { port: portResult.port })
                  : fmt(t.runtime.portFree, { port: portResult.port })}
              </Badge>
            )}
          </div>
        </div>

        {portResult && portResult.inUse && (
          <div className="mt-3 flex flex-wrap gap-2 text-[11px] text-[var(--text-secondary)]">
            {portResult.processes.map((proc) => (
              <div
                key={`${proc.pid}-${proc.address}`}
                className="inline-flex items-center gap-2 rounded-full bg-[var(--bg-surface-subtle)] px-3 py-1 font-mono-code"
              >
                <span>
                  {proc.processName} (PID {proc.pid})
                </span>
                <span className="text-[var(--text-muted)]">
                  · {proc.managedByBaseone ? t.runtime.managedByBaseOne : t.runtime.externalProcess}
                </span>
              </div>
            ))}
          </div>
        )}
      </Card>

      {/* Main Split: Sessions + Live Metrics & Logs */}
      <div className="grid min-h-0 flex-1 grid-cols-1 gap-4 xl:grid-cols-12 pb-1">
        <Card className="flex max-h-[260px] xl:max-h-none min-h-[200px] flex-col overflow-hidden p-4 xl:col-span-4">
          <div className="flex items-center justify-between gap-2 pb-3 shrink-0">
            <div className="flex items-center gap-2 min-w-0">
              <span className="text-[13px] font-semibold text-[var(--text-primary)] truncate">
                {fmt(t.runtime.sessionsTitle, { count: sessions.length })}
              </span>
              <Badge variant="success">
                {fmt(t.runtime.activeCount, {
                  count: sessions.filter(
                    (s) => s.status === "running" || s.status === "starting"
                  ).length,
                })}
              </Badge>
            </div>

            {stoppedHistoryCount > 0 && (
              <Button
                size="xs"
                variant="ghost"
                disabled={clearingHistory}
                onClick={handleClearHistory}
                title={t.runtime.clearHistory}
              >
                <Trash2 className="h-3.5 w-3.5 text-[var(--status-danger)]" />
                <span>{t.runtime.clearHistory}</span>
              </Button>
            )}
          </div>

          <div className="baseone-scroll flex-1 space-y-2 overflow-y-auto pr-0.5">
            {sessions.length === 0 ? (
              <EmptyState
                icon={<Activity className="h-5 w-5" />}
                title={t.runtime.emptySessionsTitle}
                description={t.runtime.emptySessionsDesc}
              />
            ) : (
              sessions.map((sess) => {
                const selected = sess.id === activeSession?.id;
                const isActive =
                  sess.status === "running" ||
                  sess.status === "starting" ||
                  sess.status === "stopping";
                const metrics = metricsBySession[sess.id];

                return (
                  <div
                    key={sess.id}
                    onClick={() => selectSession(sess.id)}
                    className={`group cursor-pointer rounded-2xl px-3.5 py-3 transition-colors ${
                      selected
                        ? "bg-[var(--brand-soft)] ring-1 ring-[var(--brand)]/30"
                        : "bg-[var(--bg-surface-subtle)] hover:bg-[var(--bg-surface-hover)]"
                    }`}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="truncate text-[13px] font-semibold text-[var(--text-primary)]">
                        {sess.projectName}
                      </span>
                      <div className="flex items-center gap-1 shrink-0">
                        {statusBadge(sess.status)}
                        {!isActive && (
                          <button
                            type="button"
                            onClick={(e) => {
                              e.stopPropagation();
                              deleteSession(sess.id).catch((err) =>
                                notify("error", t.common.failed, extractErrorMessage(err))
                              );
                            }}
                            title={t.runtime.deleteRecord}
                            className="opacity-0 group-hover:opacity-100 flex h-6 w-6 items-center justify-center rounded-full text-[var(--text-muted)] hover:bg-[var(--status-danger-bg)] hover:text-[var(--status-danger)] cursor-pointer transition-opacity"
                          >
                            <Trash2 className="h-3 w-3" />
                          </button>
                        )}
                      </div>
                    </div>

                    <div className="mt-1 flex flex-wrap items-center gap-1.5 text-[11px] text-[var(--text-muted)]">
                      <span>{sess.taskName}</span>
                      {sess.port && <span className="font-mono-code">:{sess.port}</span>}
                      {sess.pid && <span className="font-mono-code">PID {sess.pid}</span>}
                      {isActive && <span>· {formatElapsedSince(sess.startedAt, nowTick)}</span>}
                    </div>

                    {isActive && metrics && (
                      <div className="mt-2 flex items-center gap-3 font-mono-code text-[11px] text-[var(--text-secondary)]">
                        <span className="inline-flex items-center gap-1">
                          <Cpu className="h-3 w-3 text-[var(--brand)]" />
                          {metrics.cpuPercent.toFixed(1)}%
                        </span>
                        <span className="inline-flex items-center gap-1">
                          <MemoryStick className="h-3 w-3 text-[var(--status-success)]" />
                          {formatBytes(metrics.memoryBytes)}
                        </span>
                        <span className="inline-flex items-center gap-1 text-[var(--text-muted)]">
                          <Layers className="h-3 w-3" />
                          {fmt(t.runtime.procCount, { count: metrics.processCount })}
                        </span>
                      </div>
                    )}
                  </div>
                );
              })
            )}
          </div>
        </Card>

        <div className="flex min-h-[340px] flex-col gap-3.5 xl:col-span-8">
          {activeSession ? (
            <>
              <Card className="p-4 shrink-0 space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="text-[15px] font-semibold">{activeSession.projectName}</span>
                      <Badge variant="brand">{activeSession.taskName}</Badge>
                      {statusBadge(activeSession.status)}
                      {activeSession.port && (
                        <Badge variant="neutral" className="font-mono-code">
                          :{activeSession.port}
                        </Badge>
                      )}
                      {activeSession.exitCode !== null && (
                        <Badge variant="neutral" className="font-mono-code">
                          Exit {activeSession.exitCode}
                        </Badge>
                      )}
                    </div>
                    <div className="mt-1 flex flex-wrap items-center gap-3 text-[11.5px] text-[var(--text-muted)]">
                      <span>
                        {t.runtime.startedAt} {formatDateTime(activeSession.startedAt)}
                      </span>
                      {(activeSession.status === "running" ||
                        activeSession.status === "starting") && (
                        <span>
                          {t.runtime.uptime}{" "}
                          {formatElapsedSince(activeSession.startedAt, nowTick)}
                        </span>
                      )}
                      {activeSession.pid && (
                        <span className="font-mono-code">PID {activeSession.pid}</span>
                      )}
                    </div>
                  </div>

                  <div className="flex flex-wrap items-center gap-2">
                    {activeSession.detectedUrl && (
                      <Button
                        size="xs"
                        variant="secondary"
                        onClick={() =>
                          api
                            .openLocalUrl(activeSession.detectedUrl!, activeSession.projectId)
                            .catch((e) => notify("error", t.common.failed, extractErrorMessage(e)))
                        }
                      >
                        <ExternalLink className="h-3.5 w-3.5" />
                        {activeSession.detectedUrl}
                      </Button>
                    )}

                    <Button
                      size="xs"
                      variant="secondary"
                      onClick={() =>
                        restartSession(activeSession.id)
                          .then(() => notify("success", t.runtime.restartedTitle))
                          .catch((e) => notify("error", t.common.failed, extractErrorMessage(e)))
                      }
                    >
                      <RotateCw className="h-3.5 w-3.5" /> {t.common.restart}
                    </Button>

                    {(activeSession.status === "running" ||
                      activeSession.status === "starting") && (
                      <Button
                        size="xs"
                        variant="danger"
                        disabled={!!stoppingSessionIds[activeSession.id]}
                        onClick={() =>
                          stopSession(activeSession.id)
                            .then(() => notify("info", t.runtime.stoppedTitle))
                            .catch((e) => notify("error", t.common.failed, extractErrorMessage(e)))
                        }
                      >
                        <Square className="h-3.5 w-3.5" />
                        {stoppingSessionIds[activeSession.id]
                          ? t.runtime.stopping
                          : t.common.stop}
                      </Button>
                    )}
                  </div>
                </div>

                {/* Real-time Process Tree CPU / Memory Telemetry Strip */}
                {(activeSession.status === "running" || activeSession.status === "starting") && (
                  <div className="grid grid-cols-3 gap-2.5 pt-0.5">
                    <div className="flex items-center justify-between rounded-2xl bg-[var(--bg-surface-subtle)] px-3.5 py-2">
                      <span className="flex items-center gap-1.5 text-xs text-[var(--text-muted)]">
                        <Cpu className="h-3.5 w-3.5 text-[var(--brand)]" />
                        {t.runtime.cpuUsage}
                      </span>
                      <span className="font-mono-code text-[13px] font-semibold text-[var(--text-primary)]">
                        {activeMetrics ? `${activeMetrics.cpuPercent.toFixed(1)}%` : "—"}
                      </span>
                    </div>

                    <div className="flex items-center justify-between rounded-2xl bg-[var(--bg-surface-subtle)] px-3.5 py-2">
                      <span className="flex items-center gap-1.5 text-xs text-[var(--text-muted)]">
                        <MemoryStick className="h-3.5 w-3.5 text-[var(--status-success)]" />
                        {t.runtime.memUsage}
                      </span>
                      <span className="font-mono-code text-[13px] font-semibold text-[var(--text-primary)]">
                        {activeMetrics ? formatBytes(activeMetrics.memoryBytes) : "—"}
                      </span>
                    </div>

                    <div className="flex items-center justify-between rounded-2xl bg-[var(--bg-surface-subtle)] px-3.5 py-2">
                      <span className="flex items-center gap-1.5 text-xs text-[var(--text-muted)]">
                        <Layers className="h-3.5 w-3.5 text-indigo-500" />
                        PID Tree
                      </span>
                      <span className="font-mono-code text-[13px] font-semibold text-[var(--text-primary)]">
                        {activeMetrics
                          ? fmt(t.runtime.procCount, { count: activeMetrics.processCount })
                          : "—"}
                      </span>
                    </div>
                  </div>
                )}
              </Card>

              <LogViewer
                className="min-h-0 flex-1"
                title={`${activeSession.projectName} · ${activeSession.taskName}`}
                logs={activeLogs}
                onClear={() =>
                  clearLogs(activeSession.id).then(() => notify("info", t.runtime.logsCleared))
                }
                onExport={handleExportLogs}
                onCopySuccess={() => notify("info", t.runtime.logsCopied)}
              />
            </>
          ) : (
            <Card className="flex flex-1 items-center justify-center p-6">
              <EmptyState
                icon={<Terminal className="h-5 w-5" />}
                title={t.runtime.selectSessionTitle}
                description={t.runtime.selectSessionDesc}
              />
            </Card>
          )}
        </div>
      </div>
    </div>
  );
}
