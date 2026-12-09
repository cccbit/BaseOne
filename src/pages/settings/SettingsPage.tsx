import { useEffect, useState } from "react";
import {
  Check,
  Code2,
  Database,
  Download,
  FolderOpen,
  Globe,
  Languages,
  Monitor,
  Moon,
  Palette,
  Power,
  Save,
  Sliders,
  Sun,
  Terminal,
  Upload,
} from "lucide-react";
import { api } from "@/services/api";
import { useAppStore } from "@/stores/useAppStore";
import { useProjectStore } from "@/stores/useProjectStore";
import { useEnvStore } from "@/stores/useEnvStore";
import { useI18n } from "@/i18n";
import type {
  AppLanguage,
  AppSettings,
  CloseBehavior,
  DatabaseInfo,
  DetectedEditor,
} from "@/types";
import { extractErrorMessage, formatBytes } from "@/utils/format";
import { Badge, Button, Card, Input, Select } from "@/components/ui/primitives";

type SettingsSection = "general" | "tools" | "runtime" | "data";

const BROWSER_PRESETS = [
  { value: "", labelKey: "system" },
  { value: "chrome", label: "Google Chrome" },
  { value: "msedge", label: "Microsoft Edge" },
  { value: "firefox", label: "Firefox" },
  { value: "Safari", label: "Safari" },
  { value: "arc", label: "Arc" },
];

export function SettingsPage() {
  const settings = useAppStore((s) => s.settings);
  const updateSettings = useAppStore((s) => s.updateSettings);
  const setTheme = useAppStore((s) => s.setTheme);
  const setLanguage = useAppStore((s) => s.setLanguage);
  const setCloseBehavior = useAppStore((s) => s.setCloseBehavior);
  const notify = useAppStore((s) => s.notify);
  const { t, fmt, systemLanguage } = useI18n();

  const [section, setSection] = useState<SettingsSection>("general");
  const [form, setForm] = useState<AppSettings>(settings);
  const [editors, setEditors] = useState<DetectedEditor[]>([]);
  const [loadingEditors, setLoadingEditors] = useState(false);
  const [dbInfo, setDbInfo] = useState<DatabaseInfo | null>(null);
  const [saving, setSaving] = useState(false);

  const systemIsDark =
    typeof window !== "undefined" &&
    window.matchMedia("(prefers-color-scheme: dark)").matches;

  useEffect(() => {
    setForm(settings);
  }, [settings]);

  useEffect(() => {
    api
      .getDatabaseInfo()
      .then(setDbInfo)
      .catch(() => {});

    setLoadingEditors(true);
    api
      .detectInstalledEditors()
      .then(setEditors)
      .catch(() => {})
      .finally(() => setLoadingEditors(false));
  }, []);

  const persistPartial = async (patch: Partial<AppSettings>) => {
    const next = { ...form, ...patch };
    setForm(next);
    try {
      await updateSettings(next);
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    }
  };

  const handleSaveForm = async (e?: React.FormEvent) => {
    e?.preventDefault();
    setSaving(true);
    try {
      await updateSettings(form);
      notify("success", t.settings.savedTitle, t.settings.savedDesc);
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  const handleBrowseEditor = async () => {
    try {
      const picked = await api.pickFile(t.settings.editorBrowse, [
        { name: "Executable", extensions: ["exe", "cmd", "bat", "app", "sh"] },
      ]);
      if (picked) {
        await persistPartial({ defaultEditor: picked });
        notify("success", t.settings.savedTitle, picked);
      }
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    }
  };

  const handleBackup = async () => {
    try {
      const target = await api.pickSaveFile(
        t.settings.backupDb,
        `baseone-backup-${new Date().toISOString().slice(0, 10)}.sqlite`,
        [{ name: "SQLite", extensions: ["sqlite", "db"] }]
      );
      if (!target) return;
      const savedPath = await api.backupDatabase(target);
      notify(
        "success",
        t.settings.backupSuccess,
        fmt(t.settings.backupSuccessDesc, { path: savedPath })
      );
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    }
  };

  const handleRestore = async () => {
    try {
      const source = await api.pickFile(t.settings.restoreDb, [
        { name: "SQLite", extensions: ["sqlite", "db"] },
      ]);
      if (!source) return;
      await api.restoreDatabase(source);
      await Promise.all([
        useProjectStore.getState().fetchProjects(),
        useAppStore.getState().loadSettings(),
        useEnvStore.getState().fetchEnvironments(),
      ]);
      const nextInfo = await api.getDatabaseInfo();
      setDbInfo(nextInfo);
      notify("success", t.settings.restoreSuccess, t.settings.restoreSuccessDesc);
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    }
  };

  const navItems: Array<{
    id: SettingsSection;
    label: string;
    icon: React.ComponentType<{ className?: string }>;
  }> = [
    { id: "general", label: t.settings.navGeneral, icon: Sliders },
    { id: "tools", label: t.settings.navTools, icon: Code2 },
    { id: "runtime", label: t.settings.navRuntime, icon: Terminal },
    { id: "data", label: t.settings.navData, icon: Database },
  ];

  const isKnownBrowserPreset = BROWSER_PRESETS.some((b) => b.value === form.defaultBrowser);
  const browserSelectValue = isKnownBrowserPreset ? form.defaultBrowser : "__custom__";

  return (
    <div className="mx-auto flex h-full w-full max-w-[1600px] flex-col gap-4 pb-2">
      <h1 className="text-[22px] font-semibold tracking-tight text-[var(--text-primary)] m-0 shrink-0">
        {t.settings.title}
      </h1>

      {/* Left-Right Split Settings Layout (Stacks cleanly on narrow screens) */}
      <div className="flex min-h-0 flex-1 flex-col gap-4 lg:flex-row">
        {/* Left Settings Menu */}
        <Card className="p-2.5 lg:w-[200px] shrink-0 h-fit">
          <nav className="flex flex-row gap-1 overflow-x-auto lg:flex-col">
            {navItems.map((item) => {
              const Icon = item.icon;
              const active = section === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setSection(item.id)}
                  className={`flex items-center gap-2.5 rounded-full px-3.5 py-2.5 text-[13px] font-medium whitespace-nowrap cursor-pointer transition-colors ${
                    active
                      ? "bg-[var(--brand-soft)] text-[var(--brand)] font-semibold"
                      : "text-[var(--text-secondary)] hover:bg-[var(--bg-surface-subtle)] hover:text-[var(--text-primary)]"
                  }`}
                >
                  <Icon className="h-4 w-4 shrink-0" />
                  <span>{item.label}</span>
                </button>
              );
            })}
          </nav>
        </Card>

        {/* Right Detail Panel */}
        <div className="min-w-0 flex-1 space-y-4">
          {section === "general" && (
            <Card className="p-6 space-y-6">
              {/* Language */}
              <div className="space-y-3">
                <div className="flex items-center gap-2">
                  <Languages className="h-4 w-4 text-[var(--brand)]" />
                  <h2 className="text-[14px] font-semibold m-0">{t.settings.languageTitle}</h2>
                </div>
                <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3 max-w-xl">
                  {(
                    [
                      {
                        id: "system" as AppLanguage,
                        label:
                          systemLanguage === "en-US"
                            ? t.settings.langSystemEn
                            : t.settings.langSystemZh,
                      },
                      { id: "zh-CN" as AppLanguage, label: "简体中文" },
                      { id: "en-US" as AppLanguage, label: "English" },
                    ] as const
                  ).map((opt) => {
                    const selected = form.language === opt.id;
                    return (
                      <button
                        key={opt.id}
                        type="button"
                        onClick={() => {
                          setForm((prev) => ({ ...prev, language: opt.id }));
                          setLanguage(opt.id);
                        }}
                        className={`rounded-2xl px-4 py-3 text-center text-xs font-semibold cursor-pointer transition-all ${
                          selected
                            ? "bg-[var(--brand-soft)] text-[var(--brand)] ring-2 ring-[var(--brand)]/40"
                            : "bg-[var(--bg-surface-subtle)] text-[var(--text-secondary)] hover:bg-[var(--bg-surface-hover)]"
                        }`}
                      >
                        {opt.label}
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="h-px bg-[var(--border-subtle)]" />

              {/* Theme */}
              <div className="space-y-3">
                <div className="flex items-center gap-2">
                  <Palette className="h-4 w-4 text-[var(--brand)]" />
                  <h2 className="text-[14px] font-semibold m-0">{t.settings.appearanceTitle}</h2>
                </div>
                <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3 max-w-xl">
                  {(
                    [
                      { id: "light", label: t.settings.themeLight, icon: Sun },
                      { id: "dark", label: t.settings.themeDark, icon: Moon },
                      {
                        id: "system",
                        label: systemIsDark
                          ? t.settings.themeSystemDark
                          : t.settings.themeSystemLight,
                        icon: Monitor,
                      },
                    ] as const
                  ).map((opt) => {
                    const Icon = opt.icon;
                    const selected = form.theme === opt.id;
                    return (
                      <button
                        key={opt.id}
                        type="button"
                        onClick={() => {
                          setForm((prev) => ({ ...prev, theme: opt.id }));
                          setTheme(opt.id);
                        }}
                        className={`flex items-center justify-center gap-2 rounded-2xl px-4 py-3 text-xs font-medium cursor-pointer transition-all ${
                          selected
                            ? "bg-[var(--brand-soft)] text-[var(--brand)] ring-2 ring-[var(--brand)]/40"
                            : "bg-[var(--bg-surface-subtle)] text-[var(--text-secondary)] hover:bg-[var(--bg-surface-hover)]"
                        }`}
                      >
                        <Icon className="h-4 w-4 shrink-0" />
                        <span>{opt.label}</span>
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="h-px bg-[var(--border-subtle)]" />

              {/* Close Behavior */}
              <div className="space-y-3">
                <div className="flex items-center gap-2">
                  <Power className="h-4 w-4 text-[var(--brand)]" />
                  <h2 className="text-[14px] font-semibold m-0">
                    {t.settings.closeBehaviorTitle}
                  </h2>
                </div>
                <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 max-w-md">
                  {(
                    [
                      {
                        id: "minimize_to_tray" as CloseBehavior,
                        label: t.settings.closeMinimizeToTray,
                      },
                      { id: "quit" as CloseBehavior, label: t.settings.closeQuitApp },
                    ] as const
                  ).map((opt) => {
                    const selected = form.closeBehavior === opt.id;
                    return (
                      <button
                        key={opt.id}
                        type="button"
                        onClick={() => {
                          setForm((prev) => ({ ...prev, closeBehavior: opt.id }));
                          setCloseBehavior(opt.id);
                        }}
                        className={`rounded-2xl px-4 py-3 text-center text-xs font-semibold cursor-pointer transition-all ${
                          selected
                            ? "bg-[var(--brand-soft)] text-[var(--brand)] ring-2 ring-[var(--brand)]/40"
                            : "bg-[var(--bg-surface-subtle)] text-[var(--text-secondary)] hover:bg-[var(--bg-surface-hover)]"
                        }`}
                      >
                        {opt.label}
                      </button>
                    );
                  })}
                </div>
              </div>
            </Card>
          )}

          {section === "tools" && (
            <Card className="p-6 space-y-6">
              {/* Visual Code Editor Selector */}
              <div className="space-y-3">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <Code2 className="h-4 w-4 text-[var(--brand)]" />
                    <h2 className="text-[14px] font-semibold m-0">{t.settings.defaultEditor}</h2>
                  </div>
                  <Button size="xs" variant="secondary" onClick={handleBrowseEditor}>
                    <FolderOpen className="h-3.5 w-3.5" />
                    {t.settings.editorBrowse}
                  </Button>
                </div>

                {loadingEditors && editors.length === 0 ? (
                  <div className="rounded-2xl bg-[var(--bg-surface-subtle)] p-4 text-xs text-[var(--text-muted)]">
                    ...
                  </div>
                ) : (
                  <div className="grid grid-cols-[repeat(auto-fill,minmax(180px,1fr))] gap-2.5">
                    {editors.map((ed) => {
                      const isSelected =
                        form.defaultEditor.toLowerCase() === ed.command.toLowerCase() ||
                        (ed.executablePath != null &&
                          form.defaultEditor.toLowerCase() === ed.executablePath.toLowerCase());
                      return (
                        <button
                          key={ed.id}
                          type="button"
                          onClick={() => {
                            const chosen = ed.installed
                              ? ed.command
                              : ed.command;
                            persistPartial({ defaultEditor: chosen });
                            notify("success", t.settings.savedTitle, ed.name);
                          }}
                          className={`flex items-center justify-between gap-2 rounded-2xl px-3.5 py-3 text-left transition-all cursor-pointer ${
                            isSelected
                              ? "bg-[var(--brand-soft)] text-[var(--brand)] ring-2 ring-[var(--brand)]/40"
                              : "bg-[var(--bg-surface-subtle)] text-[var(--text-primary)] hover:bg-[var(--bg-surface-hover)]"
                          }`}
                        >
                          <div className="min-w-0">
                            <div className="flex items-center gap-1.5 text-[13px] font-semibold truncate">
                              <span>{ed.name}</span>
                              {isSelected && <Check className="h-3.5 w-3.5 shrink-0" />}
                            </div>
                            <div className="mt-0.5 flex items-center gap-1.5 text-[11px]">
                              <span
                                className={`h-1.5 w-1.5 rounded-full ${
                                  ed.installed
                                    ? "bg-[var(--status-success)]"
                                    : "bg-[var(--text-muted)]/50"
                                }`}
                              />
                              <span
                                className={
                                  ed.installed
                                    ? "text-[var(--status-success)]"
                                    : "text-[var(--text-muted)]"
                                }
                              >
                                {ed.installed
                                  ? t.settings.editorInstalled
                                  : t.settings.editorNotFound}
                              </span>
                            </div>
                          </div>
                        </button>
                      );
                    })}
                  </div>
                )}

                {/* Custom Editor Path / Command */}
                <div className="pt-1">
                  <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                    {t.settings.editorCustom}
                  </label>
                  <div className="flex items-center gap-2 max-w-xl">
                    <Input
                      value={form.defaultEditor}
                      onChange={(e) => setForm({ ...form, defaultEditor: e.target.value })}
                      placeholder="code / trae / cursor / C:\path\to\editor.exe"
                      className="font-mono-code text-xs"
                    />
                    <Button
                      size="sm"
                      variant="primary"
                      disabled={saving}
                      onClick={() => handleSaveForm()}
                    >
                      <Save className="h-3.5 w-3.5" />
                      {t.common.save}
                    </Button>
                  </div>
                </div>
              </div>

              <div className="h-px bg-[var(--border-subtle)]" />

              {/* Default Browser */}
              <div className="space-y-3">
                <div className="flex items-center gap-2">
                  <Globe className="h-4 w-4 text-[var(--brand)]" />
                  <h2 className="text-[14px] font-semibold m-0">{t.settings.defaultBrowser}</h2>
                </div>
                <div className="flex flex-wrap items-center gap-2.5 max-w-xl">
                  <Select
                    value={browserSelectValue}
                    onChange={(e) => {
                      const val = e.target.value;
                      if (val !== "__custom__") {
                        persistPartial({ defaultBrowser: val });
                        notify("success", t.settings.savedTitle);
                      }
                    }}
                    className="w-52 text-xs"
                  >
                    {BROWSER_PRESETS.map((b) => (
                      <option key={b.value} value={b.value}>
                        {b.labelKey === "system" ? t.settings.browserSystemDefault : b.label}
                      </option>
                    ))}
                    <option value="__custom__">{t.settings.browserCustom}</option>
                  </Select>

                  <Input
                    value={form.defaultBrowser}
                    onChange={(e) => setForm({ ...form, defaultBrowser: e.target.value })}
                    placeholder={t.settings.browserSystemDefault}
                    className="flex-1 min-w-[180px] font-mono-code text-xs"
                  />

                  <Button
                    size="sm"
                    variant="secondary"
                    disabled={saving}
                    onClick={() => handleSaveForm()}
                  >
                    {t.common.save}
                  </Button>
                </div>
              </div>
            </Card>
          )}

          {section === "runtime" && (
            <Card className="p-6">
              <form onSubmit={handleSaveForm} className="space-y-5 max-w-2xl">
                <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                  <div>
                    <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                      {t.settings.scanDepth}
                    </label>
                    <Input
                      type="number"
                      min={1}
                      max={4}
                      value={form.scanDepth}
                      onChange={(e) =>
                        setForm({
                          ...form,
                          scanDepth: Math.min(4, Math.max(1, Number(e.target.value) || 3)),
                        })
                      }
                      className="font-mono-code text-xs"
                    />
                  </div>
                  <div>
                    <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                      {t.settings.stopTimeout}
                    </label>
                    <Input
                      type="number"
                      min={500}
                      max={15000}
                      step={500}
                      value={form.gracefulStopTimeoutMs}
                      onChange={(e) =>
                        setForm({
                          ...form,
                          gracefulStopTimeoutMs: Math.min(
                            15000,
                            Math.max(500, Number(e.target.value) || 4000)
                          ),
                        })
                      }
                      className="font-mono-code text-xs"
                    />
                  </div>
                </div>

                <label className="flex items-center gap-2.5 text-xs text-[var(--text-secondary)] cursor-pointer select-none">
                  <input
                    type="checkbox"
                    checked={form.autoOpenBrowserOnStart}
                    onChange={(e) =>
                      setForm({ ...form, autoOpenBrowserOnStart: e.target.checked })
                    }
                    className="h-4 w-4 rounded accent-[var(--brand)]"
                  />
                  <span>{t.settings.autoOpenBrowser}</span>
                </label>

                <div className="flex justify-end pt-2">
                  <Button type="submit" variant="primary" size="sm" disabled={saving}>
                    <Save className="h-3.5 w-3.5" />
                    {saving ? t.common.saving : t.settings.saveChanges}
                  </Button>
                </div>
              </form>
            </Card>
          )}

          {section === "data" && (
            <Card className="p-6 space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <Database className="h-4 w-4 text-[var(--brand)]" />
                  <h2 className="text-[14px] font-semibold m-0">{t.settings.dbTitle}</h2>
                </div>
                {dbInfo && (
                  <div className="flex items-center gap-2">
                    <Badge variant="neutral">Schema v{dbInfo.schemaVersion}</Badge>
                    <Badge variant="neutral">
                      {dbInfo.platform} / {dbInfo.arch}
                    </Badge>
                  </div>
                )}
              </div>

              {dbInfo && (
                <div className="space-y-2 rounded-2xl bg-[var(--bg-surface-subtle)] p-4 text-xs">
                  <div className="flex items-center justify-between gap-4">
                    <span className="text-[var(--text-muted)] shrink-0">{t.settings.dbFile}</span>
                    <span className="font-mono-code text-[11.5px] truncate">{dbInfo.dbPath}</span>
                  </div>
                  <div className="flex items-center justify-between gap-4">
                    <span className="text-[var(--text-muted)] shrink-0">{t.settings.logsDir}</span>
                    <span className="font-mono-code text-[11.5px] truncate">{dbInfo.logsDir}</span>
                  </div>
                  <div className="flex items-center justify-between gap-4">
                    <span className="text-[var(--text-muted)] shrink-0">{t.settings.dbSize}</span>
                    <span className="font-mono-code text-[11.5px]">
                      {formatBytes(dbInfo.dbSizeBytes)}
                    </span>
                  </div>
                </div>
              )}

              <div className="flex flex-wrap items-center gap-2.5">
                <Button size="sm" variant="primary" onClick={handleBackup}>
                  <Download className="h-3.5 w-3.5" /> {t.settings.backupDb}
                </Button>
                <Button size="sm" variant="secondary" onClick={handleRestore}>
                  <Upload className="h-3.5 w-3.5" /> {t.settings.restoreDb}
                </Button>
                {dbInfo && (
                  <Button
                    size="sm"
                    variant="ghost"
                    onClick={() =>
                      api
                        .openDirectoryPath(dbInfo.logsDir)
                        .catch((e) => notify("error", t.common.failed, extractErrorMessage(e)))
                    }
                  >
                    <FolderOpen className="h-3.5 w-3.5" /> {t.settings.openLogsDir}
                  </Button>
                )}
              </div>
            </Card>
          )}
        </div>
      </div>
    </div>
  );
}
