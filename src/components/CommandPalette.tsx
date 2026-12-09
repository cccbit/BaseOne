import { useEffect, useMemo, useState } from "react";
import {
  Cpu,
  FolderGit2,
  Play,
  Plus,
  Search,
  Settings,
  Terminal,
} from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { useProjectStore } from "@/stores/useProjectStore";
import { useRuntimeStore } from "@/stores/useRuntimeStore";
import { useEnvStore } from "@/stores/useEnvStore";
import { useI18n } from "@/i18n";
import { extractErrorMessage } from "@/utils/format";
import { Badge, ModalDialog } from "@/components/ui/primitives";

export function CommandPalette() {
  const open = useAppStore((s) => s.commandPaletteOpen);
  const setOpen = useAppStore((s) => s.setCommandPaletteOpen);
  const setActivePage = useAppStore((s) => s.setActivePage);
  const openAddProjectModal = useAppStore((s) => s.openAddProjectModal);
  const notify = useAppStore((s) => s.notify);

  const projects = useProjectStore((s) => s.projects);
  const startProject = useRuntimeStore((s) => s.startProject);
  const refreshEnvironments = useEnvStore((s) => s.refreshEnvironments);
  const { t, fmt } = useI18n();

  const [query, setQuery] = useState("");

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setOpen(!useAppStore.getState().commandPaletteOpen);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [setOpen]);

  useEffect(() => {
    if (open) setQuery("");
  }, [open]);

  const matchedProjects = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return projects.slice(0, 6);
    return projects
      .filter(
        (p) =>
          p.name.toLowerCase().includes(q) ||
          p.path.toLowerCase().includes(q) ||
          p.techStack.some((tech) => tech.toLowerCase().includes(q)) ||
          p.tags.some((tag) => tag.toLowerCase().includes(q))
      )
      .slice(0, 8);
  }, [projects, query]);

  const handleQuickStart = async (projectId: string, projectName: string) => {
    setOpen(false);
    try {
      await startProject({ projectId });
      setActivePage("runtime");
      notify(
        "success",
        t.projects.startedTitle,
        fmt(t.projects.startedDesc, { name: projectName })
      );
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    }
  };

  return (
    <ModalDialog
      open={open}
      onClose={() => setOpen(false)}
      title={t.commandPalette.title}
      widthClass="w-[560px]"
    >
      <div className="space-y-4">
        <div className="relative">
          <Search className="pointer-events-none absolute left-3.5 top-2.5 h-4 w-4 text-[var(--text-muted)]" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t.commandPalette.placeholder}
            autoFocus
            className="h-9.5 w-full rounded-full border border-[var(--border-subtle)] bg-[var(--bg-surface-subtle)] pl-10 pr-4 text-[13px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--brand)] focus:outline-none"
          />
        </div>

        <div>
          <div className="mb-2 text-[11px] font-medium uppercase tracking-wider text-[var(--text-muted)]">
            {t.commandPalette.quickActions}
          </div>
          <div className="grid grid-cols-2 gap-2">
            <button
              type="button"
              onClick={() => {
                setOpen(false);
                openAddProjectModal();
              }}
              className="flex items-center gap-2 rounded-2xl bg-[var(--bg-surface-subtle)] px-3.5 py-2.5 text-left text-xs hover:bg-[var(--bg-surface-hover)] cursor-pointer"
            >
              <Plus className="h-3.5 w-3.5 text-[var(--brand)]" />
              <span>{t.commandPalette.actionAddProject}</span>
            </button>
            <button
              type="button"
              onClick={() => {
                setOpen(false);
                setActivePage("runtime");
              }}
              className="flex items-center gap-2 rounded-2xl bg-[var(--bg-surface-subtle)] px-3.5 py-2.5 text-left text-xs hover:bg-[var(--bg-surface-hover)] cursor-pointer"
            >
              <Terminal className="h-3.5 w-3.5 text-[var(--brand)]" />
              <span>{t.commandPalette.actionRuntime}</span>
            </button>
            <button
              type="button"
              onClick={() => {
                setOpen(false);
                setActivePage("environments");
                refreshEnvironments();
              }}
              className="flex items-center gap-2 rounded-2xl bg-[var(--bg-surface-subtle)] px-3.5 py-2.5 text-left text-xs hover:bg-[var(--bg-surface-hover)] cursor-pointer"
            >
              <Cpu className="h-3.5 w-3.5 text-[var(--brand)]" />
              <span>{t.commandPalette.actionEnvCheck}</span>
            </button>
            <button
              type="button"
              onClick={() => {
                setOpen(false);
                setActivePage("settings");
              }}
              className="flex items-center gap-2 rounded-2xl bg-[var(--bg-surface-subtle)] px-3.5 py-2.5 text-left text-xs hover:bg-[var(--bg-surface-hover)] cursor-pointer"
            >
              <Settings className="h-3.5 w-3.5 text-[var(--brand)]" />
              <span>{t.commandPalette.actionSettings}</span>
            </button>
          </div>
        </div>

        <div>
          <div className="mb-2 text-[11px] font-medium uppercase tracking-wider text-[var(--text-muted)]">
            {fmt(t.commandPalette.projectsCount, { count: matchedProjects.length })}
          </div>
          {matchedProjects.length === 0 ? (
            <div className="rounded-2xl bg-[var(--bg-surface-subtle)] py-6 text-center text-xs text-[var(--text-muted)]">
              {t.commandPalette.noMatch}
            </div>
          ) : (
            <div className="space-y-1.5">
              {matchedProjects.map((p) => (
                <div
                  key={p.id}
                  className="flex items-center justify-between gap-2 rounded-2xl bg-[var(--bg-surface-subtle)] px-3.5 py-2.5 hover:bg-[var(--bg-surface-hover)]"
                >
                  <button
                    type="button"
                    onClick={() => {
                      useAppStore.getState().setSearchQuery(p.name);
                      setActivePage("projects");
                      setOpen(false);
                    }}
                    className="flex min-w-0 flex-1 items-center gap-2.5 text-left cursor-pointer"
                  >
                    <FolderGit2 className="h-4 w-4 shrink-0 text-[var(--brand)]" />
                    <div className="min-w-0">
                      <div className="flex items-center gap-2">
                        <span className="text-[13px] font-medium truncate">{p.name}</span>
                        {p.defaultPort && (
                          <Badge variant="neutral" className="font-mono-code">
                            :{p.defaultPort}
                          </Badge>
                        )}
                      </div>
                      <div className="truncate font-mono-code text-[11px] text-[var(--text-muted)]">
                        {p.path}
                      </div>
                    </div>
                  </button>
                  {p.startCommand && (
                    <button
                      type="button"
                      onClick={() => handleQuickStart(p.id, p.name)}
                      className="flex items-center gap-1 rounded-full bg-[var(--brand)] px-3 py-1 text-xs font-medium text-white hover:bg-[var(--brand-hover)] cursor-pointer"
                    >
                      <Play className="h-3 w-3" /> {t.common.start}
                    </button>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </ModalDialog>
  );
}
