import { useMemo, useState } from "react";
import {
  AlertTriangle,
  Code2,
  Cpu,
  ExternalLink,
  FolderOpen,
  FolderSearch,
  Hammer,
  LayoutGrid,
  List,
  MemoryStick,
  Network,
  Pencil,
  Play,
  Plus,
  Search,
  Square,
  Star,
  Terminal,
  Trash2,
} from "lucide-react";
import { api } from "@/services/api";
import { useAppStore } from "@/stores/useAppStore";
import { useProjectStore } from "@/stores/useProjectStore";
import { useRuntimeStore } from "@/stores/useRuntimeStore";
import { useEnvStore } from "@/stores/useEnvStore";
import { useI18n } from "@/i18n";
import type { Project } from "@/types";
import { extractErrorMessage, formatBytes } from "@/utils/format";
import {
  Badge,
  Button,
  Card,
  EmptyState,
  ModalDialog,
  Select,
} from "@/components/ui/primitives";
import { ScanDirectoryDialog } from "@/components/ScanDirectoryDialog";

export function ProjectsPage() {
  const projects = useProjectStore((s) => s.projects);
  const loading = useProjectStore((s) => s.loading);
  const selectedCategory = useProjectStore((s) => s.selectedCategory);
  const selectedTag = useProjectStore((s) => s.selectedTag);
  const onlyFavorites = useProjectStore((s) => s.onlyFavorites);
  const viewMode = useProjectStore((s) => s.viewMode);
  const setSelectedCategory = useProjectStore((s) => s.setSelectedCategory);
  const setSelectedTag = useProjectStore((s) => s.setSelectedTag);
  const setOnlyFavorites = useProjectStore((s) => s.setOnlyFavorites);
  const setViewMode = useProjectStore((s) => s.setViewMode);
  const deleteProject = useProjectStore((s) => s.deleteProject);
  const toggleFavorite = useProjectStore((s) => s.toggleFavorite);
  const relocateProject = useProjectStore((s) => s.relocateProject);

  const searchQuery = useAppStore((s) => s.searchQuery);
  const setSearchQuery = useAppStore((s) => s.setSearchQuery);
  const openAddProjectModal = useAppStore((s) => s.openAddProjectModal);
  const openEditProjectModal = useAppStore((s) => s.openEditProjectModal);
  const openBuildDialog = useAppStore((s) => s.openBuildDialog);
  const setActivePage = useAppStore((s) => s.setActivePage);
  const notify = useAppStore((s) => s.notify);

  const sessions = useRuntimeStore((s) => s.sessions);
  const metricsBySession = useRuntimeStore((s) => s.metricsBySession);
  const startProject = useRuntimeStore((s) => s.startProject);
  const stopSession = useRuntimeStore((s) => s.stopSession);
  const startingProjectIds = useRuntimeStore((s) => s.startingProjectIds);
  const stoppingSessionIds = useRuntimeStore((s) => s.stoppingSessionIds);
  const compatibility = useEnvStore((s) => s.compatibility);
  const { t, fmt } = useI18n();

  const [scanModalOpen, setScanModalOpen] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<Project | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [selectedTaskByProject, setSelectedTaskByProject] = useState<Record<string, string>>({});

  const categories = useMemo(() => {
    const set = new Set<string>();
    projects.forEach((p) => {
      if (p.category) set.add(p.category);
    });
    return Array.from(set).sort();
  }, [projects]);

  const allTags = useMemo(() => {
    const set = new Set<string>();
    projects.forEach((p) => p.tags.forEach((tag) => set.add(tag)));
    return Array.from(set).sort();
  }, [projects]);

  const filteredProjects = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return projects.filter((p) => {
      if (onlyFavorites && !p.isFavorite) return false;
      if (selectedCategory !== "ALL" && p.category !== selectedCategory) return false;
      if (selectedTag !== "ALL" && !p.tags.includes(selectedTag)) return false;
      if (!q) return true;
      return (
        p.name.toLowerCase().includes(q) ||
        p.path.toLowerCase().includes(q) ||
        p.description.toLowerCase().includes(q) ||
        String(p.defaultPort ?? "").includes(q) ||
        p.techStack.some((tech) => tech.toLowerCase().includes(q)) ||
        p.tags.some((tag) => tag.toLowerCase().includes(q))
      );
    });
  }, [projects, searchQuery, selectedCategory, selectedTag, onlyFavorites]);

  const handleStart = async (project: Project) => {
    const chosenTaskId = selectedTaskByProject[project.id] || project.tasks[0]?.id || null;
    try {
      const preflight = await api.preflightStartProject({
        projectId: project.id,
        taskId: chosenTaskId,
      });
      if (!preflight.ok) {
        notify("error", t.common.failed, preflight.errors.join("; "));
        return;
      }
      if (preflight.portStatus?.inUse) {
        const proc = preflight.portStatus.processes[0];
        notify(
          "warning",
          fmt(t.projects.portInUseTitle, { port: preflight.portStatus.port }),
          fmt(t.projects.portInUseDesc, {
            proc: proc?.processName ?? t.common.unknown,
            pid: proc?.pid ?? "-",
          })
        );
      }
      await startProject({ projectId: project.id, taskId: chosenTaskId });
      notify(
        "success",
        t.projects.startedTitle,
        fmt(t.projects.startedDesc, { name: project.name })
      );
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    }
  };

  const handleStop = async (sessionId: string, projectName: string) => {
    try {
      await stopSession(sessionId);
      notify(
        "info",
        t.projects.stoppedTitle,
        fmt(t.projects.stoppedDesc, { name: projectName })
      );
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    }
  };

  const handleRelocate = async (project: Project) => {
    const newPath = await api.pickDirectory(project.name);
    if (!newPath) return;
    try {
      await relocateProject(project.id, newPath);
      notify("success", t.projects.relocatedTitle, newPath);
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    }
  };

  const confirmDelete = async () => {
    if (!deleteTarget) return;
    setDeleting(true);
    try {
      await deleteProject(deleteTarget.id);
      notify(
        "success",
        t.projects.deletedTitle,
        fmt(t.projects.deletedDesc, { name: deleteTarget.name })
      );
      setDeleteTarget(null);
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    } finally {
      setDeleting(false);
    }
  };

  return (
    <div className="mx-auto w-full max-w-[1800px] space-y-4 pb-4">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-4">
        <h1 className="text-[22px] font-semibold tracking-tight text-[var(--text-primary)] m-0">
          {t.projects.title}
        </h1>

        <div className="flex items-center gap-2.5">
          <Button variant="surface" size="sm" onClick={() => setScanModalOpen(true)}>
            <FolderSearch className="h-3.5 w-3.5" />
            {t.common.scanDirectory}
          </Button>
          <Button variant="primary" size="sm" onClick={openAddProjectModal}>
            <Plus className="h-3.5 w-3.5" />
            {t.common.addProject}
          </Button>
        </div>
      </div>

      {/* Filter Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-1.5 rounded-full bg-[var(--bg-surface)] p-1.5 shadow-[var(--shadow-card)]">
          <button
            type="button"
            onClick={() => {
              setSelectedCategory("ALL");
              setOnlyFavorites(false);
            }}
            className={`rounded-full px-3.5 py-1 text-xs font-medium transition-colors cursor-pointer ${
              selectedCategory === "ALL" && !onlyFavorites
                ? "bg-[var(--brand-soft)] text-[var(--brand)] font-semibold"
                : "text-[var(--text-secondary)] hover:bg-[var(--bg-surface-subtle)]"
            }`}
          >
            {fmt(t.projects.allCount, { count: projects.length })}
          </button>

          <button
            type="button"
            onClick={() => setOnlyFavorites(!onlyFavorites)}
            className={`flex items-center gap-1 rounded-full px-3.5 py-1 text-xs font-medium transition-colors cursor-pointer ${
              onlyFavorites
                ? "bg-[var(--brand-soft)] text-[var(--brand)] font-semibold"
                : "text-[var(--text-secondary)] hover:bg-[var(--bg-surface-subtle)]"
            }`}
          >
            <Star className={`h-3 w-3 ${onlyFavorites ? "fill-current" : ""}`} />
            {t.projects.favorites}
          </button>

          {categories.map((c) => (
            <button
              key={c}
              type="button"
              onClick={() => {
                setSelectedCategory(selectedCategory === c ? "ALL" : c);
                setOnlyFavorites(false);
              }}
              className={`rounded-full px-3.5 py-1 text-xs font-medium transition-colors cursor-pointer ${
                selectedCategory === c
                  ? "bg-[var(--brand-soft)] text-[var(--brand)] font-semibold"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-surface-subtle)]"
              }`}
            >
              {c}
            </button>
          ))}
        </div>

        <div className="flex flex-1 sm:flex-initial items-center gap-2">
          {allTags.length > 0 && (
            <Select
              value={selectedTag}
              onChange={(e) => setSelectedTag(e.target.value)}
              className="h-9.5 w-28 sm:w-32 rounded-full bg-[var(--bg-surface)] border-none shadow-[var(--shadow-card)] text-xs"
            >
              <option value="ALL">{t.projects.allTags}</option>
              {allTags.map((tag) => (
                <option key={tag} value={tag}>
                  #{tag}
                </option>
              ))}
            </Select>
          )}

          <div className="relative flex-1 sm:w-56 md:w-64">
            <Search className="pointer-events-none absolute left-3.5 top-2.5 h-4 w-4 text-[var(--text-muted)]" />
            <input
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder={t.projects.searchPlaceholder}
              className="h-9.5 w-full rounded-full bg-[var(--bg-surface)] pl-10 pr-4 text-xs text-[var(--text-primary)] placeholder:text-[var(--text-muted)] shadow-[var(--shadow-card)] focus:outline-none focus:ring-2 focus:ring-[var(--brand)]/25"
            />
          </div>

          {/* Grid / List View Switcher */}
          <div className="flex items-center gap-0.5 rounded-full bg-[var(--bg-surface)] p-1 shadow-[var(--shadow-card)]">
            <button
              type="button"
              onClick={() => setViewMode("grid")}
              title={t.projects.gridView}
              aria-label={t.projects.gridView}
              className={`flex h-7.5 w-8 items-center justify-center rounded-full transition-colors cursor-pointer ${
                viewMode === "grid"
                  ? "bg-[var(--brand-soft)] text-[var(--brand)]"
                  : "text-[var(--text-muted)] hover:text-[var(--text-primary)]"
              }`}
            >
              <LayoutGrid className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              onClick={() => setViewMode("list")}
              title={t.projects.listView}
              aria-label={t.projects.listView}
              className={`flex h-7.5 w-8 items-center justify-center rounded-full transition-colors cursor-pointer ${
                viewMode === "list"
                  ? "bg-[var(--brand-soft)] text-[var(--brand)]"
                  : "text-[var(--text-muted)] hover:text-[var(--text-primary)]"
              }`}
            >
              <List className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>
      </div>

      {/* Project Cards */}
      {loading && projects.length === 0 ? (
        <Card className="p-10 text-center text-xs text-[var(--text-muted)]">
          {t.projects.loading}
        </Card>
      ) : filteredProjects.length === 0 ? (
        <Card className="p-6">
          <EmptyState
            icon={<FolderOpen className="h-5 w-5" />}
            title={
              projects.length === 0 ? t.projects.emptyTitle : t.projects.emptyFilteredTitle
            }
            description={
              projects.length === 0 ? t.projects.emptyDesc : t.projects.emptyFilteredDesc
            }
            action={
              projects.length === 0 ? (
                <div className="flex items-center gap-2.5">
                  <Button size="sm" variant="primary" onClick={openAddProjectModal}>
                    <Plus className="h-3.5 w-3.5" /> {t.common.addProject}
                  </Button>
                  <Button size="sm" variant="secondary" onClick={() => setScanModalOpen(true)}>
                    <FolderSearch className="h-3.5 w-3.5" /> {t.common.scanDirectory}
                  </Button>
                </div>
              ) : (
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => {
                    setSearchQuery("");
                    setSelectedCategory("ALL");
                    setSelectedTag("ALL");
                    setOnlyFavorites(false);
                  }}
                >
                  {t.projects.resetFilters}
                </Button>
              )
            }
          />
        </Card>
      ) : viewMode === "list" ? (
        <Card className="overflow-hidden divide-y divide-[var(--border-subtle)]">
          {filteredProjects.map((project) => {
            const activeSession = sessions.find(
              (s) =>
                s.projectId === project.id &&
                (s.status === "running" || s.status === "starting" || s.status === "stopping")
            );
            const liveMetrics = activeSession ? metricsBySession[activeSession.id] : undefined;
            const envCompat = compatibility.find((c) => c.projectId === project.id);
            const isStarting = !!startingProjectIds[project.id];
            const isStopping = activeSession ? !!stoppingSessionIds[activeSession.id] : false;
            const selectedTaskId =
              selectedTaskByProject[project.id] ?? project.tasks[0]?.id ?? "";
            const selectedTask = project.tasks.find((task) => task.id === selectedTaskId);
            const displayPort =
              activeSession?.port ?? selectedTask?.port ?? project.defaultPort ?? null;
            const visitUrl = activeSession?.detectedUrl || project.localUrl;

            return (
              <div
                key={project.id}
                className="flex flex-wrap items-center justify-between gap-3 px-4 py-3 hover:bg-[var(--bg-surface-subtle)]/70 transition-colors"
              >
                {/* Left: Favorite + Avatar + Name + Port + Path/Stack */}
                <div className="flex min-w-0 flex-1 items-center gap-3">
                  <button
                    type="button"
                    onClick={() => toggleFavorite(project.id)}
                    title={
                      project.isFavorite ? t.projects.favoriteRemove : t.projects.favoriteAdd
                    }
                    className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-[var(--text-muted)] hover:bg-[var(--bg-surface-hover)] cursor-pointer"
                  >
                    <Star
                      className={`h-3.5 w-3.5 ${
                        project.isFavorite ? "fill-amber-400 text-amber-400" : ""
                      }`}
                    />
                  </button>

                  <div
                    className={`flex h-9 w-9 shrink-0 items-center justify-center rounded-xl text-xs font-semibold ${
                      activeSession
                        ? "bg-[var(--brand)] text-white"
                        : "bg-[var(--bg-surface-subtle)] text-[var(--brand)]"
                    }`}
                  >
                    {project.name.slice(0, 2).toUpperCase()}
                  </div>

                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="truncate text-[14px] font-semibold text-[var(--text-primary)]">
                        {project.name}
                      </span>

                      <Badge
                        variant={activeSession ? "success" : displayPort ? "brand" : "neutral"}
                        className="font-mono-code"
                      >
                        <Network className="h-3 w-3" />
                        {displayPort ? `:${displayPort}` : t.projects.portNotSet}
                      </Badge>

                      <span className="hidden sm:inline text-[11px] text-[var(--text-muted)]">
                        {t.projectTypes[project.projectType] ?? project.projectType}
                        {project.packageManager ? ` · ${project.packageManager}` : ""}
                      </span>

                      {activeSession && (
                        <Badge variant="success">
                          <span className="h-1.5 w-1.5 rounded-full bg-current" />
                          {t.common.running}
                        </Badge>
                      )}

                      {!project.pathExists && (
                        <Badge variant="danger">{t.projects.dirMissing}</Badge>
                      )}

                      {envCompat &&
                        (envCompat.overallStatus === "missing" ||
                          envCompat.overallStatus === "incompatible") && (
                          <Badge
                            variant="warning"
                            title={envCompat.checks
                              .filter((c) => c.status !== "satisfied")
                              .map((c) => c.message)
                              .join("; ")}
                          >
                            <AlertTriangle className="h-3 w-3" />
                          </Badge>
                        )}
                    </div>

                    <div className="mt-0.5 flex flex-wrap items-center gap-3 text-[11px] text-[var(--text-muted)]">
                      <button
                        type="button"
                        onClick={() => {
                          navigator.clipboard.writeText(project.path);
                          notify("info", t.projects.pathCopied, project.path);
                        }}
                        title={t.projects.clickCopyPath}
                        className="truncate max-w-[360px] font-mono-code hover:text-[var(--text-primary)] cursor-pointer text-left"
                      >
                        {project.path}
                      </button>

                      {project.startCommand && (
                        <span className="hidden lg:inline truncate max-w-[240px] font-mono-code">
                          $ {project.startCommand}
                        </span>
                      )}

                      {liveMetrics && (
                        <span className="inline-flex items-center gap-2 font-mono-code text-[11px] text-[var(--text-primary)]">
                          <span className="inline-flex items-center gap-1">
                            <Cpu className="h-3 w-3 text-[var(--brand)]" />
                            {liveMetrics.cpuPercent.toFixed(1)}%
                          </span>
                          <span className="inline-flex items-center gap-1">
                            <MemoryStick className="h-3 w-3 text-[var(--status-success)]" />
                            {formatBytes(liveMetrics.memoryBytes)}
                          </span>
                        </span>
                      )}
                    </div>
                  </div>
                </div>

                {/* Right: Primary Controls + Tool Icons */}
                <div className="flex flex-wrap items-center gap-1.5 shrink-0">
                  {!project.pathExists ? (
                    <Button size="xs" variant="secondary" onClick={() => handleRelocate(project)}>
                      {t.projects.relocateDir}
                    </Button>
                  ) : activeSession ? (
                    <>
                      <Button
                        size="xs"
                        variant="danger"
                        disabled={isStopping}
                        onClick={() => handleStop(activeSession.id, project.name)}
                      >
                        <Square className="h-3 w-3" />
                        {isStopping ? t.projects.stopping : t.common.stop}
                      </Button>
                      <Button
                        size="xs"
                        variant="secondary"
                        onClick={() => {
                          useRuntimeStore.getState().selectSession(activeSession.id);
                          setActivePage("runtime");
                        }}
                      >
                        <Terminal className="h-3 w-3" /> {t.common.logs}
                      </Button>
                    </>
                  ) : (
                    <>
                      {project.tasks.length > 1 && (
                        <Select
                          value={selectedTaskId}
                          onChange={(e) =>
                            setSelectedTaskByProject((prev) => ({
                              ...prev,
                              [project.id]: e.target.value,
                            }))
                          }
                          className="h-7.5 w-28 rounded-full text-xs"
                        >
                          {project.tasks.map((task) => (
                            <option key={task.id} value={task.id}>
                              {task.name}
                            </option>
                          ))}
                        </Select>
                      )}
                      <Button
                        size="xs"
                        variant="primary"
                        disabled={!project.startCommand || isStarting}
                        onClick={() => handleStart(project)}
                      >
                        <Play className="h-3 w-3" />
                        {isStarting ? t.common.starting : t.common.start}
                      </Button>
                    </>
                  )}

                  {project.buildCommand && project.pathExists && (
                    <Button
                      size="xs"
                      variant="secondary"
                      onClick={() => openBuildDialog(project.id)}
                    >
                      <Hammer className="h-3 w-3" /> {t.common.build}
                    </Button>
                  )}

                  <span className="mx-0.5 hidden sm:inline-block h-4 w-px bg-[var(--border-subtle)]" />

                  {visitUrl && (
                    <Button
                      size="iconSm"
                      variant="ghost"
                      onClick={() =>
                        api
                          .openLocalUrl(visitUrl, project.id)
                          .catch((e) => notify("error", t.common.failed, extractErrorMessage(e)))
                      }
                      title={`${t.common.visit} ${visitUrl}`}
                    >
                      <ExternalLink className="h-3.5 w-3.5" />
                    </Button>
                  )}
                  <Button
                    size="iconSm"
                    variant="ghost"
                    onClick={() =>
                      api
                        .openProjectInEditor(project.id)
                        .catch((e) => notify("error", t.common.failed, extractErrorMessage(e)))
                    }
                    title={t.common.openEditor}
                  >
                    <Code2 className="h-3.5 w-3.5" />
                  </Button>
                  <Button
                    size="iconSm"
                    variant="ghost"
                    onClick={() =>
                      api
                        .openProjectDirectory(project.id)
                        .catch((e) => notify("error", t.common.failed, extractErrorMessage(e)))
                    }
                    title={t.common.openFolder}
                  >
                    <FolderOpen className="h-3.5 w-3.5" />
                  </Button>
                  <Button
                    size="iconSm"
                    variant="ghost"
                    onClick={() => openEditProjectModal(project.id)}
                    title={t.common.edit}
                  >
                    <Pencil className="h-3.5 w-3.5" />
                  </Button>
                  <Button
                    size="iconSm"
                    variant="ghost"
                    onClick={() => setDeleteTarget(project)}
                    title={t.common.delete}
                  >
                    <Trash2 className="h-3.5 w-3.5 text-[var(--status-danger)]" />
                  </Button>
                </div>
              </div>
            );
          })}
        </Card>
      ) : (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(340px,1fr))] gap-4">
          {filteredProjects.map((project) => {
            const activeSession = sessions.find(
              (s) =>
                s.projectId === project.id &&
                (s.status === "running" || s.status === "starting" || s.status === "stopping")
            );
            const liveMetrics = activeSession ? metricsBySession[activeSession.id] : undefined;
            const envCompat = compatibility.find((c) => c.projectId === project.id);
            const isStarting = !!startingProjectIds[project.id];
            const isStopping = activeSession ? !!stoppingSessionIds[activeSession.id] : false;
            const selectedTaskId =
              selectedTaskByProject[project.id] ?? project.tasks[0]?.id ?? "";
            const selectedTask = project.tasks.find((task) => task.id === selectedTaskId);

            // 无论是否运行，始终解析展示端口号（活跃会话端口 > 选中任务端口 > 默认端口）
            const displayPort =
              activeSession?.port ?? selectedTask?.port ?? project.defaultPort ?? null;
            const visitUrl = activeSession?.detectedUrl || project.localUrl;

            return (
              <Card
                key={project.id}
                className="flex flex-col justify-between gap-3.5 p-5 hover:shadow-[var(--shadow-card-hover)]"
              >
                {/* Header */}
                <div className="flex items-start justify-between gap-3">
                  <div className="flex min-w-0 items-center gap-3">
                    <div
                      className={`flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl text-sm font-semibold ${
                        activeSession
                          ? "bg-[var(--brand)] text-white"
                          : "bg-[var(--bg-surface-subtle)] text-[var(--brand)]"
                      }`}
                    >
                      {project.name.slice(0, 2).toUpperCase()}
                    </div>
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <h2 className="truncate text-[15px] font-semibold text-[var(--text-primary)] m-0">
                          {project.name}
                        </h2>

                        {/* Always-Visible Port Badge (Even When Stopped) */}
                        <Badge
                          variant={activeSession ? "success" : displayPort ? "brand" : "neutral"}
                          className="font-mono-code"
                        >
                          <Network className="h-3 w-3" />
                          {displayPort ? `:${displayPort}` : t.projects.portNotSet}
                        </Badge>

                        {activeSession && (
                          <Badge variant="success">
                            <span className="h-1.5 w-1.5 rounded-full bg-current" />
                            {t.common.running}
                          </Badge>
                        )}
                        {!project.pathExists && (
                          <Badge variant="danger">{t.projects.dirMissing}</Badge>
                        )}
                      </div>

                      <div className="mt-0.5 flex flex-wrap items-center gap-1.5 text-[11.5px] text-[var(--text-muted)]">
                        <span>
                          {t.projectTypes[project.projectType] ?? project.projectType}
                        </span>
                        {project.packageManager && <span>· {project.packageManager}</span>}
                        {project.techStack.slice(0, 2).map((tech) => (
                          <span key={tech}>· {tech}</span>
                        ))}
                      </div>
                    </div>
                  </div>

                  {/* Top-Right Compact Controls */}
                  <div className="flex items-center gap-0.5 shrink-0">
                    <button
                      type="button"
                      onClick={() => toggleFavorite(project.id)}
                      title={
                        project.isFavorite ? t.projects.favoriteRemove : t.projects.favoriteAdd
                      }
                      className="flex h-8 w-8 items-center justify-center rounded-full text-[var(--text-muted)] hover:bg-[var(--bg-surface-subtle)] cursor-pointer"
                    >
                      <Star
                        className={`h-4 w-4 ${
                          project.isFavorite ? "fill-amber-400 text-amber-400" : ""
                        }`}
                      />
                    </button>
                    <button
                      type="button"
                      onClick={() => openEditProjectModal(project.id)}
                      title={t.common.edit}
                      className="flex h-8 w-8 items-center justify-center rounded-full text-[var(--text-muted)] hover:bg-[var(--bg-surface-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
                    >
                      <Pencil className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      onClick={() => setDeleteTarget(project)}
                      title={t.common.delete}
                      className="flex h-8 w-8 items-center justify-center rounded-full text-[var(--text-muted)] hover:bg-[var(--status-danger-bg)] hover:text-[var(--status-danger)] cursor-pointer"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>

                {/* Click-to-Copy Path + Command + Live CPU/Mem Strip */}
                <button
                  type="button"
                  onClick={() => {
                    navigator.clipboard.writeText(project.path);
                    notify("info", t.projects.pathCopied, project.path);
                  }}
                  title={t.projects.clickCopyPath}
                  className="w-full rounded-2xl bg-[var(--bg-surface-subtle)] px-4 py-3 text-left space-y-1.5 hover:bg-[var(--bg-surface-hover)] transition-colors cursor-pointer"
                >
                  <div className="truncate font-mono-code text-[11.5px] text-[var(--text-secondary)]">
                    {project.path}
                  </div>
                  <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-[var(--text-muted)]">
                    <span className="truncate font-mono-code">
                      {project.startCommand ? `$ ${project.startCommand}` : t.projects.noStartCommand}
                    </span>

                    {liveMetrics ? (
                      <span className="inline-flex items-center gap-2.5 font-mono-code text-[11px] text-[var(--text-primary)] shrink-0">
                        <span className="inline-flex items-center gap-1">
                          <Cpu className="h-3 w-3 text-[var(--brand)]" />
                          {liveMetrics.cpuPercent.toFixed(1)}%
                        </span>
                        <span className="inline-flex items-center gap-1">
                          <MemoryStick className="h-3 w-3 text-[var(--status-success)]" />
                          {formatBytes(liveMetrics.memoryBytes)}
                        </span>
                      </span>
                    ) : project.buildOutputDir && project.buildCommand ? (
                      <span className="font-mono-code shrink-0">→ {project.buildOutputDir}</span>
                    ) : null}
                  </div>
                  {envCompat &&
                    (envCompat.overallStatus === "missing" ||
                      envCompat.overallStatus === "incompatible") && (
                      <div className="flex items-center gap-1.5 pt-0.5 text-[11px] text-[var(--status-warning)]">
                        <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
                        <span className="truncate">
                          {envCompat.checks
                            .filter((c) => c.status !== "satisfied")
                            .map((c) => c.message)
                            .join("; ")}
                        </span>
                      </div>
                    )}
                </button>

                {/* Action Row */}
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    {!project.pathExists ? (
                      <Button size="sm" variant="secondary" onClick={() => handleRelocate(project)}>
                        {t.projects.relocateDir}
                      </Button>
                    ) : activeSession ? (
                      <>
                        <Button
                          size="sm"
                          variant="danger"
                          disabled={isStopping}
                          onClick={() => handleStop(activeSession.id, project.name)}
                        >
                          <Square className="h-3.5 w-3.5" />
                          {isStopping ? t.projects.stopping : t.common.stop}
                        </Button>
                        <Button
                          size="sm"
                          variant="secondary"
                          onClick={() => {
                            useRuntimeStore.getState().selectSession(activeSession.id);
                            setActivePage("runtime");
                          }}
                        >
                          <Terminal className="h-3.5 w-3.5" /> {t.common.logs}
                        </Button>
                      </>
                    ) : (
                      <>
                        {project.tasks.length > 1 && (
                          <Select
                            value={selectedTaskId}
                            onChange={(e) =>
                              setSelectedTaskByProject((prev) => ({
                                ...prev,
                                [project.id]: e.target.value,
                              }))
                            }
                            className="h-8.5 w-32 rounded-full text-xs"
                          >
                            {project.tasks.map((task) => (
                              <option key={task.id} value={task.id}>
                                {task.name}
                              </option>
                            ))}
                          </Select>
                        )}
                        <Button
                          size="sm"
                          variant="primary"
                          disabled={!project.startCommand || isStarting}
                          onClick={() => handleStart(project)}
                        >
                          <Play className="h-3.5 w-3.5" />
                          {isStarting ? t.common.starting : t.common.start}
                        </Button>
                      </>
                    )}

                    {project.buildCommand && project.pathExists && (
                      <Button
                        size="sm"
                        variant="secondary"
                        onClick={() => openBuildDialog(project.id)}
                      >
                        <Hammer className="h-3.5 w-3.5" /> {t.common.build}
                      </Button>
                    )}
                  </div>

                  {/* External Tool Icons */}
                  <div className="flex items-center gap-1">
                    {visitUrl && (
                      <Button
                        size="iconSm"
                        variant="ghost"
                        onClick={() =>
                          api
                            .openLocalUrl(visitUrl, project.id)
                            .catch((e) => notify("error", t.common.failed, extractErrorMessage(e)))
                        }
                        title={`${t.common.visit} ${visitUrl}`}
                      >
                        <ExternalLink className="h-4 w-4" />
                      </Button>
                    )}
                    <Button
                      size="iconSm"
                      variant="ghost"
                      onClick={() =>
                        api
                          .openProjectInEditor(project.id)
                          .catch((e) => notify("error", t.common.failed, extractErrorMessage(e)))
                      }
                      title={t.common.openEditor}
                    >
                      <Code2 className="h-4 w-4" />
                    </Button>
                    <Button
                      size="iconSm"
                      variant="ghost"
                      onClick={() =>
                        api
                          .openProjectDirectory(project.id)
                          .catch((e) => notify("error", t.common.failed, extractErrorMessage(e)))
                      }
                      title={t.common.openFolder}
                    >
                      <FolderOpen className="h-4 w-4" />
                    </Button>
                  </div>
                </div>
              </Card>
            );
          })}
        </div>
      )}

      <ScanDirectoryDialog open={scanModalOpen} onClose={() => setScanModalOpen(false)} />

      <ModalDialog
        open={!!deleteTarget}
        onClose={() => setDeleteTarget(null)}
        title={t.projects.deleteModalTitle}
        description={t.projects.deleteModalDesc}
        widthClass="w-[460px]"
        footer={
          <>
            <Button variant="secondary" autoFocus onClick={() => setDeleteTarget(null)}>
              {t.common.cancel}
            </Button>
            <Button variant="dangerSolid" onClick={confirmDelete} disabled={deleting}>
              {deleting ? t.projects.deleting : t.projects.confirmDelete}
            </Button>
          </>
        }
      >
        {deleteTarget && (
          <div className="rounded-2xl bg-[var(--bg-surface-subtle)] p-4 text-xs">
            <div className="font-semibold text-[var(--text-primary)]">{deleteTarget.name}</div>
            <div className="mt-1 font-mono-code text-[11px] text-[var(--text-muted)] break-all">
              {deleteTarget.path}
            </div>
          </div>
        )}
      </ModalDialog>
    </div>
  );
}
