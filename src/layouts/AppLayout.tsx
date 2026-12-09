import React, { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Activity,
  Copy,
  Cpu,
  FolderKanban,
  Languages,
  Minus,
  Moon,
  Search,
  Settings,
  Square,
  Sun,
  X,
} from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { useRuntimeStore } from "@/stores/useRuntimeStore";
import { useEnvStore } from "@/stores/useEnvStore";
import { useI18n } from "@/i18n";
import type { NavPage, ResolvedLanguage } from "@/types";
import { BrandLogo } from "@/components/BrandLogo";

const SIDEBAR_ITEMS: Array<{
  id: NavPage;
  icon: React.ComponentType<{ className?: string }>;
}> = [
  { id: "projects", icon: FolderKanban },
  { id: "runtime", icon: Activity },
  { id: "environments", icon: Cpu },
  { id: "settings", icon: Settings },
];

export function AppLayout({ children }: { children: React.ReactNode }) {
  const activePage = useAppStore((s) => s.activePage);
  const setActivePage = useAppStore((s) => s.setActivePage);
  const setCommandPaletteOpen = useAppStore((s) => s.setCommandPaletteOpen);
  const settings = useAppStore((s) => s.settings);
  const setTheme = useAppStore((s) => s.setTheme);
  const setLanguage = useAppStore((s) => s.setLanguage);

  const sessions = useRuntimeStore((s) => s.sessions);
  const environments = useEnvStore((s) => s.environments);
  const { t, language, systemLanguage } = useI18n();

  const [isMaximized, setIsMaximized] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    try {
      const win = getCurrentWindow();
      win.isMaximized().then(setIsMaximized).catch(() => {});
      win
        .onResized(() => {
          win.isMaximized().then(setIsMaximized).catch(() => {});
        })
        .then((fn) => {
          unlisten = fn;
        })
        .catch(() => {});
    } catch {
      // ignore
    }
    return () => {
      unlisten?.();
    };
  }, []);

  const runningCount = sessions.filter(
    (s) => s.status === "running" || s.status === "starting"
  ).length;
  const phase1Issues = environments.filter(
    (e) => e.phase === 1 && (!e.installed || !e.healthy)
  ).length;

  const isCurrentlyDark =
    settings.theme === "dark" ||
    (settings.theme === "system" &&
      typeof window !== "undefined" &&
      window.matchMedia("(prefers-color-scheme: dark)").matches);

  const handleQuickThemeToggle = () => {
    const systemDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
    const target: "light" | "dark" = isCurrentlyDark ? "light" : "dark";
    const systemScheme: "light" | "dark" = systemDark ? "dark" : "light";
    if (target === systemScheme && settings.theme !== "light" && settings.theme !== "dark") {
      setTheme("system");
    } else {
      setTheme(target);
    }
  };

  const handleToggleLanguage = () => {
    const target: ResolvedLanguage = language === "zh-CN" ? "en-US" : "zh-CN";
    if (target === systemLanguage) {
      setLanguage("system");
    } else {
      setLanguage(target);
    }
  };

  const handleWindowMinimize = () => {
    try {
      getCurrentWindow().minimize();
    } catch {}
  };

  const handleWindowToggleMaximize = async () => {
    try {
      const win = getCurrentWindow();
      await win.toggleMaximize();
      setIsMaximized(await win.isMaximized());
    } catch {}
  };

  const handleWindowClose = () => {
    try {
      getCurrentWindow().close();
    } catch {}
  };

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-[var(--bg-app)] text-[var(--text-primary)] select-none">
      {/* Custom Frameless Title Bar */}
      <header
        data-tauri-drag-region
        onDoubleClick={(e) => {
          if ((e.target as HTMLElement).closest("button")) return;
          handleWindowToggleMaximize();
        }}
        className="flex h-[46px] shrink-0 items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-surface)]/90 backdrop-blur-md pl-4 pr-2"
      >
        <div data-tauri-drag-region className="flex items-center gap-2.5">
          <BrandLogo size={22} />
          <span
            data-tauri-drag-region
            className="text-[14px] font-semibold tracking-tight text-[var(--text-primary)]"
          >
            BaseOne
          </span>
        </div>

        <div data-tauri-drag-region className="flex-1 h-full" />

        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={handleToggleLanguage}
            aria-label={t.nav.switchLanguage}
            title={t.nav.switchLanguage}
            className="flex h-7 items-center gap-1 rounded-full bg-[var(--bg-surface-subtle)] px-2.5 text-[11.5px] font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-surface-hover)] hover:text-[var(--text-primary)] cursor-pointer transition-colors"
          >
            <Languages className="h-3.5 w-3.5 text-[var(--brand)]" />
            <span>{language === "zh-CN" ? "中文" : "EN"}</span>
          </button>

          <button
            type="button"
            onClick={handleQuickThemeToggle}
            aria-label={isCurrentlyDark ? t.nav.switchToLight : t.nav.switchToDark}
            title={isCurrentlyDark ? t.nav.switchToLight : t.nav.switchToDark}
            className="flex h-7 w-7 items-center justify-center rounded-full text-[var(--text-secondary)] hover:bg-[var(--bg-surface-subtle)] hover:text-[var(--text-primary)] cursor-pointer transition-colors"
          >
            {isCurrentlyDark ? <Sun className="h-3.5 w-3.5" /> : <Moon className="h-3.5 w-3.5" />}
          </button>

          <button
            type="button"
            onClick={() => setCommandPaletteOpen(true)}
            aria-label={t.nav.globalSearch}
            title={t.nav.globalSearch}
            className="flex h-7 w-7 items-center justify-center rounded-full text-[var(--text-secondary)] hover:bg-[var(--bg-surface-subtle)] hover:text-[var(--text-primary)] cursor-pointer transition-colors"
          >
            <Search className="h-3.5 w-3.5" />
          </button>

          <span className="mx-1.5 h-4 w-px bg-[var(--border-subtle)]" />

          <div className="flex items-center gap-0.5">
            <button
              type="button"
              onClick={handleWindowMinimize}
              aria-label={t.nav.minimize}
              title={t.nav.minimize}
              className="flex h-7 w-8 items-center justify-center rounded-lg text-[var(--text-secondary)] hover:bg-[var(--bg-surface-subtle)] hover:text-[var(--text-primary)] cursor-pointer transition-colors"
            >
              <Minus className="h-3.5 w-3.5" />
            </button>

            <button
              type="button"
              onClick={handleWindowToggleMaximize}
              aria-label={isMaximized ? t.nav.restore : t.nav.maximize}
              title={isMaximized ? t.nav.restore : t.nav.maximize}
              className="flex h-7 w-8 items-center justify-center rounded-lg text-[var(--text-secondary)] hover:bg-[var(--bg-surface-subtle)] hover:text-[var(--text-primary)] cursor-pointer transition-colors"
            >
              {isMaximized ? (
                <Copy className="h-3 w-3 rotate-90" />
              ) : (
                <Square className="h-3 w-3" />
              )}
            </button>

            <button
              type="button"
              onClick={handleWindowClose}
              aria-label={t.nav.closeWindow}
              title={t.nav.closeWindow}
              className="flex h-7 w-8 items-center justify-center rounded-lg text-[var(--text-secondary)] hover:bg-red-500 hover:text-white cursor-pointer transition-colors"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>
      </header>

      {/* Responsive Body: Narrow (<860px) collapses sidebar to sleek 60px icon rail; Wide expands to 164px */}
      <div className="flex min-h-0 flex-1 gap-3.5 p-3.5 md:gap-5 md:p-4">
        <aside className="flex w-[60px] md:w-[164px] shrink-0 flex-col rounded-[22px] bg-[var(--bg-surface)] p-2 md:p-2.5 shadow-[var(--shadow-card)] transition-[width] duration-150">
          <nav aria-label="Primary Navigation" className="space-y-1">
            {SIDEBAR_ITEMS.map((item) => {
              const Icon = item.icon;
              const active = activePage === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setActivePage(item.id)}
                  title={t.nav[item.id]}
                  aria-label={t.nav[item.id]}
                  className={`relative flex w-full items-center justify-center md:justify-between rounded-full h-10 md:h-auto md:px-3.5 md:py-2.5 text-[13px] font-medium transition-all duration-150 cursor-pointer ${
                    active
                      ? "bg-[var(--brand-soft)] text-[var(--brand)] font-semibold"
                      : "text-[var(--text-secondary)] hover:bg-[var(--bg-surface-subtle)] hover:text-[var(--text-primary)]"
                  }`}
                >
                  <span className="flex items-center gap-2.5">
                    <Icon className="h-4 w-4 shrink-0" />
                    <span className="hidden md:inline">{t.nav[item.id]}</span>
                  </span>

                  {item.id === "runtime" && runningCount > 0 && (
                    <span className="absolute right-1 top-1 md:static inline-flex h-4 min-w-4 md:h-5 md:min-w-5 items-center justify-center rounded-full bg-[var(--status-success-bg)] px-1 md:px-1.5 text-[10px] font-semibold text-[var(--status-success)]">
                      {runningCount}
                    </span>
                  )}

                  {item.id === "environments" && phase1Issues > 0 && (
                    <span className="absolute right-2 top-2 md:static h-2 w-2 rounded-full bg-[var(--status-warning)]" />
                  )}
                </button>
              );
            })}
          </nav>
        </aside>

        {/* Fluid Full-Width Responsive Workspace */}
        <main className="baseone-scroll min-w-0 flex-1 overflow-y-auto pr-0.5 select-text">
          {children}
        </main>
      </div>
    </div>
  );
}
