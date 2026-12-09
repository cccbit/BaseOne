import { useEffect, useMemo, useState } from "react";
import {
  FolderOpen,
  Hammer,
  Info,
  Network,
  Play,
  Plus,
  Sparkles,
  Trash2,
  Wrench,
} from "lucide-react";
import { api } from "@/services/api";
import { useAppStore } from "@/stores/useAppStore";
import { useProjectStore } from "@/stores/useProjectStore";
import { useEnvStore } from "@/stores/useEnvStore";
import { useI18n } from "@/i18n";
import type {
  CommandPreset,
  DetectedProjectConfig,
  Project,
  ProjectInput,
  ProjectTaskInput,
} from "@/types";
import { extractErrorMessage } from "@/utils/format";
import {
  Badge,
  Button,
  Input,
  ModalDialog,
  Select,
  Textarea,
} from "@/components/ui/primitives";

type TabKey = "basic" | "runtime" | "build" | "tools";

interface KeyValuePair {
  key: string;
  value: string;
}

function recordToPairs(rec: Record<string, string>): KeyValuePair[] {
  return Object.entries(rec).map(([key, value]) => ({ key, value }));
}

function pairsToRecord(pairs: KeyValuePair[]): Record<string, string> {
  const out: Record<string, string> = {};
  for (const p of pairs) {
    const k = p.key.trim();
    if (k) out[k] = p.value;
  }
  return out;
}

function syncLocalUrlWithPort(currentUrl: string, nextPortRaw: string): string {
  const trimmedPort = nextPortRaw.trim();
  const trimmedUrl = currentUrl.trim();

  if (!trimmedPort) {
    if (/^https?:\/\/(localhost|127\.0\.0\.1)(:\d+)?\/?$/i.test(trimmedUrl)) {
      return "";
    }
    return currentUrl;
  }

  const portNum = Number(trimmedPort);
  if (Number.isNaN(portNum) || portNum < 1 || portNum > 65535) {
    return currentUrl;
  }

  if (!trimmedUrl) {
    return `http://localhost:${portNum}`;
  }

  const localMatch = trimmedUrl.match(
    /^(https?:\/\/(?:localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1\]))(?::\d+)?(\/.*)?$/i
  );
  if (localMatch) {
    const hostPart = localMatch[1];
    const pathPart = localMatch[2] ?? "";
    return `${hostPart}:${portNum}${pathPart}`;
  }

  return currentUrl;
}

function buildGenericStartPresets(
  pm: string,
  projectType: string,
  portStr: string,
  detectedPresets: CommandPreset[]
): CommandPreset[] {
  const port = portStr.trim() || "5173";
  const presets: CommandPreset[] = [];
  const pushUnique = (
    label: string,
    command: string,
    source: string,
    presetPort: number | null = null
  ) => {
    if (!command.trim()) return;
    if (!presets.some((p) => p.command === command)) {
      presets.push({ label, command, source, port: presetPort });
    }
  };

  for (const item of detectedPresets) {
    pushUnique(item.label, item.command, item.source, item.port ?? null);
  }

  if (pm === "pnpm") {
    pushUnique("pnpm dev", "pnpm dev", "preset");
    pushUnique("pnpm start", "pnpm start", "preset");
  } else if (pm === "yarn") {
    pushUnique("yarn dev", "yarn dev", "preset");
    pushUnique("yarn start", "yarn start", "preset");
  } else if (pm === "bun") {
    pushUnique("bun run dev", "bun run dev", "preset");
    pushUnique("bun run start", "bun run start", "preset");
  } else {
    pushUnique("npm run dev", "npm run dev", "preset");
    pushUnique("pnpm dev", "pnpm dev", "preset");
    pushUnique("yarn dev", "yarn dev", "preset");
    pushUnique("bun run dev", "bun run dev", "preset");
    pushUnique("npm start", "npm start", "preset");
  }

  if (projectType === "python") {
    pushUnique("FastAPI (uvicorn)", `uvicorn main:app --reload --port ${port}`, "preset");
    pushUnique("Django runserver", `python manage.py runserver ${port}`, "preset");
    pushUnique("Flask run", `flask run --port ${port}`, "preset");
  }

  pushUnique("Static Serve (npx serve)", `npx --yes serve -l ${port} .`, "preset");
  pushUnique("Python HTTP Server", `python -m http.server ${port}`, "preset");

  return presets;
}

function buildGenericBuildPresets(
  pm: string,
  detectedPresets: CommandPreset[]
): CommandPreset[] {
  const presets: CommandPreset[] = [];
  const pushUnique = (label: string, command: string, source: string) => {
    if (!command.trim()) return;
    if (!presets.some((p) => p.command === command)) {
      presets.push({ label, command, source, port: null });
    }
  };

  for (const item of detectedPresets) {
    pushUnique(item.label, item.command, item.source);
  }

  if (pm === "pnpm") {
    pushUnique("pnpm build", "pnpm build", "preset");
  } else if (pm === "yarn") {
    pushUnique("yarn build", "yarn build", "preset");
  } else if (pm === "bun") {
    pushUnique("bun run build", "bun run build", "preset");
  }
  pushUnique("npm run build", "npm run build", "preset");
  pushUnique("pnpm build", "pnpm build", "preset");
  pushUnique("npm run generate", "npm run generate", "preset");
  pushUnique("bun run build", "bun run build", "preset");

  return presets;
}

const COMMON_OUTPUT_DIRS = ["dist", "build", "out", "public", ".next"];

export function ProjectFormDialog() {
  const open = useAppStore((s) => s.addProjectModalOpen);
  const editingProjectId = useAppStore((s) => s.editingProjectId);
  const closeProjectModal = useAppStore((s) => s.closeProjectModal);
  const notify = useAppStore((s) => s.notify);

  const projects = useProjectStore((s) => s.projects);
  const createProject = useProjectStore((s) => s.createProject);
  const updateProject = useProjectStore((s) => s.updateProject);
  const { t, fmt } = useI18n();

  const editingProject: Project | undefined = editingProjectId
    ? projects.find((p) => p.id === editingProjectId)
    : undefined;

  const [activeTab, setActiveTab] = useState<TabKey>("basic");
  const [saving, setSaving] = useState(false);
  const [detecting, setDetecting] = useState(false);
  const [detectionInfo, setDetectionInfo] = useState<DetectedProjectConfig | null>(null);

  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [path, setPath] = useState("");
  const [projectType, setProjectType] = useState("vite");
  const [techStackText, setTechStackText] = useState("");
  const [packageManager, setPackageManager] = useState("");
  const [category, setCategory] = useState("General");
  const [tagsText, setTagsText] = useState("");
  const [isFavorite, setIsFavorite] = useState(false);

  const [startCommand, setStartCommand] = useState("");
  const [workDir, setWorkDir] = useState("");
  const [defaultPort, setDefaultPort] = useState("");
  const [localUrl, setLocalUrl] = useState("");
  const [envFile, setEnvFile] = useState("");
  const [envPairs, setEnvPairs] = useState<KeyValuePair[]>([]);
  const [tasks, setTasks] = useState<ProjectTaskInput[]>([]);

  const [buildCommand, setBuildCommand] = useState("");
  const [buildWorkDir, setBuildWorkDir] = useState("");
  const [buildOutputDir, setBuildOutputDir] = useState("dist");
  const [buildEnvPairs, setBuildEnvPairs] = useState<KeyValuePair[]>([]);

  const [defaultEditor, setDefaultEditor] = useState("");
  const [defaultBrowser, setDefaultBrowser] = useState("");
  const [editorOpenMode, setEditorOpenMode] = useState("workspace");

  useEffect(() => {
    if (!open) return;
    setActiveTab("basic");
    setDetectionInfo(null);
    if (editingProject) {
      setName(editingProject.name);
      setDescription(editingProject.description);
      setPath(editingProject.path);
      setProjectType(editingProject.projectType);
      setTechStackText(editingProject.techStack.join(", "));
      setPackageManager(editingProject.packageManager ?? "");
      setCategory(editingProject.category);
      setTagsText(editingProject.tags.join(", "));
      setIsFavorite(editingProject.isFavorite);
      setStartCommand(editingProject.startCommand);
      setWorkDir(editingProject.workDir);
      setDefaultPort(editingProject.defaultPort ? String(editingProject.defaultPort) : "");
      setLocalUrl(
        editingProject.localUrl ||
          (editingProject.defaultPort ? `http://localhost:${editingProject.defaultPort}` : "")
      );
      setEnvFile(editingProject.envFile);
      setEnvPairs(recordToPairs(editingProject.envVars));
      setTasks(
        editingProject.tasks.map((task) => ({
          id: task.id,
          name: task.name,
          taskType: task.taskType,
          command: task.command,
          workDir: task.workDir,
          port: task.port,
          envVars: task.envVars,
          envFile: task.envFile,
          autoOpenBrowser: task.autoOpenBrowser,
          sortOrder: task.sortOrder,
        }))
      );
      setBuildCommand(editingProject.buildCommand);
      setBuildWorkDir(editingProject.buildWorkDir);
      setBuildOutputDir(editingProject.buildOutputDir || "dist");
      setBuildEnvPairs(recordToPairs(editingProject.buildEnvVars));
      setDefaultEditor(editingProject.defaultEditor);
      setDefaultBrowser(editingProject.defaultBrowser);
      setEditorOpenMode(editingProject.editorOpenMode || "workspace");

      if (editingProject.pathExists) {
        api
          .detectProjectDirectory(editingProject.path)
          .then((info) => setDetectionInfo(info))
          .catch(() => {});
      }
    } else {
      setName("");
      setDescription("");
      setPath("");
      setProjectType("vite");
      setTechStackText("");
      setPackageManager("");
      setCategory("General");
      setTagsText("");
      setIsFavorite(false);
      setStartCommand("");
      setWorkDir("");
      setDefaultPort("");
      setLocalUrl("");
      setEnvFile("");
      setEnvPairs([]);
      setTasks([]);
      setBuildCommand("");
      setBuildWorkDir("");
      setBuildOutputDir("dist");
      setBuildEnvPairs([]);
      setDefaultEditor("");
      setDefaultBrowser("");
      setEditorOpenMode("workspace");
    }
  }, [open, editingProject]);

  const startPresets = useMemo(
    () =>
      buildGenericStartPresets(
        packageManager,
        projectType,
        defaultPort,
        detectionInfo?.suggestedStartCommands ?? []
      ),
    [packageManager, projectType, defaultPort, detectionInfo?.suggestedStartCommands]
  );

  const buildPresets = useMemo(
    () =>
      buildGenericBuildPresets(
        packageManager,
        detectionInfo?.suggestedBuildCommands ?? []
      ),
    [packageManager, detectionInfo?.suggestedBuildCommands]
  );

  const selectedStartPresetValue = startPresets.some((p) => p.command === startCommand.trim())
    ? startCommand.trim()
    : "__custom__";

  const selectedBuildPresetValue = buildPresets.some((p) => p.command === buildCommand.trim())
    ? buildCommand.trim()
    : "__custom__";

  const handlePortChange = (nextPort: string) => {
    const prevPortNum = defaultPort.trim() ? Number(defaultPort.trim()) : null;
    const nextPortNum = nextPort.trim() ? Number(nextPort.trim()) : null;
    setDefaultPort(nextPort);
    setLocalUrl((prevUrl) => syncLocalUrlWithPort(prevUrl, nextPort));

    if (
      nextPortNum !== null &&
      !Number.isNaN(nextPortNum) &&
      nextPortNum >= 1 &&
      nextPortNum <= 65535
    ) {
      setTasks((prev) =>
        prev.map((task, idx) =>
          idx === 0 && (task.port == null || task.port === prevPortNum)
            ? { ...task, port: nextPortNum }
            : task
        )
      );
    }
  };

  const handleStartCommandChange = (nextCmd: string) => {
    const prevCmd = startCommand;
    setStartCommand(nextCmd);
    setTasks((prev) =>
      prev.map((task, idx) =>
        idx === 0 && (!task.command || task.command === prevCmd)
          ? { ...task, command: nextCmd }
          : task
      )
    );
  };

  const handleSelectStartPreset = (cmd: string) => {
    if (cmd === "__custom__") return;
    handleStartCommandChange(cmd);
    const matched = startPresets.find((p) => p.command === cmd);
    if (matched?.port) {
      handlePortChange(String(matched.port));
    }
  };

  const runAutoDetect = async (targetPath: string) => {
    if (!targetPath.trim()) return;
    setDetecting(true);
    try {
      const detected = await api.detectProjectDirectory(targetPath.trim());
      setDetectionInfo(detected);
      setName(detected.name);
      setProjectType(detected.projectType);
      setTechStackText(detected.techStack.join(", "));
      setPackageManager(detected.packageManager ?? "");
      setStartCommand(detected.startCommand);
      setBuildCommand(detected.buildCommand);
      setBuildOutputDir(detected.buildOutputDir || "dist");
      setDefaultPort(detected.defaultPort ? String(detected.defaultPort) : "");
      setLocalUrl(
        detected.localUrl ||
          (detected.defaultPort ? `http://localhost:${detected.defaultPort}` : "")
      );
      setEnvFile(detected.envFile);
      setTasks(detected.suggestedTasks);
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    } finally {
      setDetecting(false);
    }
  };

  const handlePickFolder = async () => {
    try {
      const dir = await api.pickDirectory(t.projectForm.pickDir);
      if (dir) {
        setPath(dir);
        if (!editingProject) {
          await runAutoDetect(dir);
        }
      }
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!path.trim()) {
      notify("warning", t.projectForm.errNeedPath);
      setActiveTab("basic");
      return;
    }
    if (!name.trim()) {
      notify("warning", t.projectForm.errNeedName);
      setActiveTab("basic");
      return;
    }

    const parsedPort = defaultPort.trim() ? Number(defaultPort.trim()) : null;
    if (
      parsedPort !== null &&
      (Number.isNaN(parsedPort) || parsedPort < 1 || parsedPort > 65535)
    ) {
      notify("warning", t.projectForm.errBadPort, t.projectForm.errBadPortDesc);
      setActiveTab("runtime");
      return;
    }

    const finalLocalUrl =
      localUrl.trim() || (parsedPort ? `http://localhost:${parsedPort}` : "");

    const input: ProjectInput = {
      name: name.trim(),
      description: description.trim(),
      icon: "globe",
      path: path.trim(),
      projectType,
      techStack: techStackText
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean),
      packageManager: packageManager.trim() || null,
      category: category.trim() || "General",
      tags: tagsText
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean),
      isFavorite,
      startCommand: startCommand.trim(),
      workDir: workDir.trim(),
      defaultPort: parsedPort,
      envVars: pairsToRecord(envPairs),
      envFile: envFile.trim(),
      localUrl: finalLocalUrl,
      buildCommand: buildCommand.trim(),
      buildWorkDir: buildWorkDir.trim(),
      buildOutputDir: buildOutputDir.trim() || "dist",
      buildEnvVars: pairsToRecord(buildEnvPairs),
      defaultEditor: defaultEditor.trim(),
      defaultBrowser: defaultBrowser.trim(),
      editorOpenMode,
      requiredRuntimes:
        detectionInfo?.requiredRuntimes ?? editingProject?.requiredRuntimes ?? [],
      tasks: tasks.filter((task) => task.name.trim() && task.command.trim()),
    };

    setSaving(true);
    try {
      if (editingProject) {
        await updateProject(editingProject.id, input);
        notify("success", t.projectForm.updatedTitle, input.name);
      } else {
        await createProject(input);
        notify("success", t.projectForm.addedTitle, input.name);
      }
      useEnvStore.getState().fetchCompatibility();
      closeProjectModal();
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  const menuItems: Array<{
    key: TabKey;
    label: string;
    icon: React.ComponentType<{ className?: string }>;
  }> = [
    { key: "basic", label: t.projectForm.tabBasic, icon: Info },
    { key: "runtime", label: t.projectForm.tabRuntime, icon: Play },
    { key: "build", label: t.projectForm.tabBuild, icon: Hammer },
    { key: "tools", label: t.projectForm.tabTools, icon: Wrench },
  ];

  return (
    <ModalDialog
      open={open}
      onClose={closeProjectModal}
      title={
        editingProject
          ? fmt(t.projectForm.editTitle, { name: editingProject.name })
          : t.projectForm.addTitle
      }
      widthClass="w-[min(820px,calc(100vw-32px))]"
      lightDismiss={false}
      footer={
        <>
          <Button variant="secondary" onClick={closeProjectModal}>
            {t.common.cancel}
          </Button>
          <Button variant="primary" onClick={handleSubmit} disabled={saving}>
            {saving
              ? t.common.saving
              : editingProject
              ? t.projectForm.saveChanges
              : t.projectForm.confirmAdd}
          </Button>
        </>
      }
    >
      <form onSubmit={handleSubmit} className="flex flex-col sm:flex-row gap-4 sm:gap-5 min-h-[420px]">
        {/* Left Vertical Menu (switches to horizontal pill bar on ultra-narrow windows) */}
        <nav className="flex sm:w-[148px] shrink-0 flex-row sm:flex-col gap-1 overflow-x-auto sm:border-r border-[var(--border-subtle)] sm:pr-4 pb-2 sm:pb-0">
          {menuItems.map((item) => {
            const Icon = item.icon;
            const active = activeTab === item.key;
            return (
              <button
                key={item.key}
                type="button"
                onClick={() => setActiveTab(item.key)}
                className={`flex items-center gap-2 rounded-full px-3.5 py-2 text-xs font-medium whitespace-nowrap cursor-pointer transition-colors ${
                  active
                    ? "bg-[var(--brand-soft)] text-[var(--brand)] font-semibold"
                    : "text-[var(--text-secondary)] hover:bg-[var(--bg-surface-subtle)] hover:text-[var(--text-primary)]"
                }`}
              >
                <Icon className="h-3.5 w-3.5 shrink-0" />
                <span>{item.label}</span>
              </button>
            );
          })}
        </nav>

        {/* Right Form Content Area */}
        <div className="min-w-0 flex-1 space-y-4">
          {activeTab === "basic" && (
            <div className="space-y-3.5">
              <div>
                <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                  {t.projectForm.projectDir}
                </label>
                <div className="flex items-center gap-2">
                  <Input
                    value={path}
                    onChange={(e) => setPath(e.target.value)}
                    placeholder={t.projectForm.dirPlaceholder}
                    className="font-mono-code text-xs"
                    autoFocus
                  />
                  <Button variant="secondary" size="sm" onClick={handlePickFolder}>
                    <FolderOpen className="h-3.5 w-3.5" />
                    {t.projectForm.pickDir}
                  </Button>
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={() => runAutoDetect(path)}
                    disabled={!path.trim() || detecting}
                  >
                    <Sparkles className="h-3.5 w-3.5 text-[var(--brand)]" />
                    {detecting ? t.projectForm.detecting : t.projectForm.detectConfig}
                  </Button>
                </div>
                {detectionInfo && detectionInfo.defaultPort && detectionInfo.portSource && (
                  <div className="mt-2 flex flex-wrap items-center gap-1.5">
                    <Badge variant="brand" className="font-mono-code">
                      <Network className="h-3 w-3" />
                      {fmt(t.projectForm.portSourceBadge, {
                        port: detectionInfo.defaultPort,
                        source: detectionInfo.portSource,
                      })}
                    </Badge>
                    {detectionInfo.detectedFiles.slice(0, 5).map((f) => (
                      <Badge key={f} variant="neutral" className="font-mono-code text-[10px]">
                        {f}
                      </Badge>
                    ))}
                  </div>
                )}
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.projectName}
                  </label>
                  <Input
                    value={name}
                    onChange={(e) => setName(e.target.value)}
                    placeholder={t.projectForm.namePlaceholder}
                  />
                </div>
                <div>
                  <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.projectType}
                  </label>
                  <Select value={projectType} onChange={(e) => setProjectType(e.target.value)}>
                    {Object.entries(t.projectTypes).map(([k, label]) => (
                      <option key={k} value={k}>
                        {label}
                      </option>
                    ))}
                  </Select>
                </div>
              </div>

              <div className="grid grid-cols-3 gap-3">
                <div>
                  <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.packageManager}
                  </label>
                  <Select value={packageManager} onChange={(e) => setPackageManager(e.target.value)}>
                    <option value="">{t.projectForm.pmCustom}</option>
                    <option value="pnpm">pnpm</option>
                    <option value="npm">npm</option>
                    <option value="yarn">Yarn</option>
                    <option value="bun">Bun</option>
                    <option value="pip">pip</option>
                    <option value="uv">uv</option>
                    <option value="cargo">Cargo</option>
                  </Select>
                </div>
                <div>
                  <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.category}
                  </label>
                  <Input
                    value={category}
                    onChange={(e) => setCategory(e.target.value)}
                    placeholder={t.projectForm.categoryPlaceholder}
                  />
                </div>
                <div>
                  <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.tags}
                  </label>
                  <Input
                    value={tagsText}
                    onChange={(e) => setTagsText(e.target.value)}
                    placeholder={t.projectForm.tagsPlaceholder}
                  />
                </div>
              </div>

              {/* Start Command & Port */}
              <div className="grid grid-cols-12 gap-3 rounded-2xl bg-[var(--bg-surface-subtle)] p-3.5">
                <div className="col-span-9">
                  <label className="mb-1 block text-[11px] font-medium text-[var(--text-muted)]">
                    {t.projectForm.startCommand}
                  </label>
                  <div className="flex items-center gap-2">
                    <Select
                      value={selectedStartPresetValue}
                      onChange={(e) => handleSelectStartPreset(e.target.value)}
                      className="h-8.5 w-40 text-xs bg-[var(--bg-surface)]"
                    >
                      {startPresets.map((preset) => (
                        <option key={preset.command} value={preset.command}>
                          {preset.label}
                        </option>
                      ))}
                      <option value="__custom__">{t.projectForm.customCommandOption}</option>
                    </Select>
                    <Input
                      value={startCommand}
                      onChange={(e) => handleStartCommandChange(e.target.value)}
                      placeholder={t.projectForm.startCommandPlaceholder}
                      className="h-8.5 flex-1 font-mono-code text-xs bg-[var(--bg-surface)]"
                    />
                  </div>
                </div>
                <div className="col-span-3">
                  <label className="mb-1 block text-[11px] font-medium text-[var(--text-muted)]">
                    {t.projectForm.defaultPort}
                  </label>
                  <Input
                    type="number"
                    value={defaultPort}
                    onChange={(e) => handlePortChange(e.target.value)}
                    placeholder="5173"
                    className="h-8.5 font-mono-code text-xs bg-[var(--bg-surface)]"
                  />
                </div>
              </div>

              <div>
                <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                  {t.projectForm.techStack}
                </label>
                <Input
                  value={techStackText}
                  onChange={(e) => setTechStackText(e.target.value)}
                  placeholder={t.projectForm.techStackPlaceholder}
                />
              </div>

              <div>
                <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                  {t.projectForm.description}
                </label>
                <Textarea
                  rows={2}
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  placeholder={t.projectForm.descPlaceholder}
                />
              </div>
            </div>
          )}

          {activeTab === "runtime" && (
            <div className="space-y-4">
              <div className="grid grid-cols-12 gap-3">
                <div className="col-span-4">
                  <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.commandPreset}
                  </label>
                  <Select
                    value={selectedStartPresetValue}
                    onChange={(e) => handleSelectStartPreset(e.target.value)}
                    className="text-xs"
                  >
                    {startPresets.map((preset) => (
                      <option key={preset.command} value={preset.command}>
                        {preset.label}
                      </option>
                    ))}
                    <option value="__custom__">{t.projectForm.customCommandOption}</option>
                  </Select>
                </div>
                <div className="col-span-5">
                  <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.startCommand}
                  </label>
                  <Input
                    value={startCommand}
                    onChange={(e) => handleStartCommandChange(e.target.value)}
                    placeholder={t.projectForm.startCommandPlaceholder}
                    className="font-mono-code text-xs"
                  />
                </div>
                <div className="col-span-3">
                  <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.defaultPort}
                  </label>
                  <Input
                    type="number"
                    value={defaultPort}
                    onChange={(e) => handlePortChange(e.target.value)}
                    placeholder="5173"
                    className="font-mono-code text-xs"
                  />
                </div>
              </div>

              <div className="grid grid-cols-3 gap-3">
                <div>
                  <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.workDir}
                  </label>
                  <Input
                    value={workDir}
                    onChange={(e) => setWorkDir(e.target.value)}
                    placeholder={t.projectForm.workDirPlaceholder}
                    className="font-mono-code text-xs"
                  />
                </div>
                <div>
                  <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.envFile}
                  </label>
                  <Input
                    value={envFile}
                    onChange={(e) => setEnvFile(e.target.value)}
                    placeholder=".env.local"
                    className="font-mono-code text-xs"
                  />
                </div>
                <div>
                  <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.localUrl}
                  </label>
                  <Input
                    value={localUrl}
                    onChange={(e) => setLocalUrl(e.target.value)}
                    placeholder={
                      defaultPort ? `http://localhost:${defaultPort}` : "http://localhost:5173"
                    }
                    className="font-mono-code text-xs"
                  />
                </div>
              </div>

              <div>
                <div className="mb-1.5 flex items-center justify-between">
                  <label className="text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.customEnvVars}
                  </label>
                  <Button
                    size="xs"
                    variant="ghost"
                    onClick={() => setEnvPairs((prev) => [...prev, { key: "", value: "" }])}
                  >
                    <Plus className="h-3 w-3" /> {t.projectForm.addVar}
                  </Button>
                </div>
                {envPairs.length > 0 && (
                  <div className="space-y-2">
                    {envPairs.map((pair, idx) => (
                      <div key={idx} className="flex items-center gap-2">
                        <Input
                          value={pair.key}
                          onChange={(e) =>
                            setEnvPairs((prev) =>
                              prev.map((item, i) =>
                                i === idx ? { ...item, key: e.target.value } : item
                              )
                            )
                          }
                          placeholder="KEY"
                          className="w-40 font-mono-code text-xs h-8.5"
                        />
                        <Input
                          value={pair.value}
                          onChange={(e) =>
                            setEnvPairs((prev) =>
                              prev.map((item, i) =>
                                i === idx ? { ...item, value: e.target.value } : item
                              )
                            )
                          }
                          placeholder="VALUE"
                          className="flex-1 font-mono-code text-xs h-8.5"
                        />
                        <Button
                          size="iconSm"
                          variant="ghost"
                          onClick={() => setEnvPairs((prev) => prev.filter((_, i) => i !== idx))}
                        >
                          <Trash2 className="h-3.5 w-3.5 text-[var(--status-danger)]" />
                        </Button>
                      </div>
                    ))}
                  </div>
                )}
              </div>

              <div>
                <div className="mb-1.5 flex items-center justify-between">
                  <label className="text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.multiTasks}
                  </label>
                  <Button
                    size="xs"
                    variant="ghost"
                    onClick={() =>
                      setTasks((prev) => [
                        ...prev,
                        {
                          name: `Task ${prev.length + 1}`,
                          taskType: "custom",
                          command: "",
                          workDir: "",
                          port: null,
                          autoOpenBrowser: false,
                        },
                      ])
                    }
                  >
                    <Plus className="h-3 w-3" /> {t.projectForm.addTask}
                  </Button>
                </div>
                {tasks.length > 0 && (
                  <div className="space-y-2">
                    {tasks.map((task, idx) => (
                      <div
                        key={idx}
                        className="grid grid-cols-12 items-center gap-2 rounded-2xl bg-[var(--bg-surface-subtle)] p-2"
                      >
                        <Input
                          value={task.name}
                          onChange={(e) =>
                            setTasks((prev) =>
                              prev.map((item, i) =>
                                i === idx ? { ...item, name: e.target.value } : item
                              )
                            )
                          }
                          placeholder={t.projectForm.taskNamePlaceholder}
                          className="col-span-3 h-8 text-xs bg-[var(--bg-surface)]"
                        />
                        <Select
                          value={task.taskType}
                          onChange={(e) =>
                            setTasks((prev) =>
                              prev.map((item, i) =>
                                i === idx ? { ...item, taskType: e.target.value } : item
                              )
                            )
                          }
                          className="col-span-2 h-8 text-xs bg-[var(--bg-surface)]"
                        >
                          <option value="dev">Dev</option>
                          <option value="preview">Preview</option>
                          <option value="frontend">Frontend</option>
                          <option value="backend">Backend</option>
                          <option value="custom">Custom</option>
                        </Select>
                        <Input
                          value={task.command}
                          onChange={(e) =>
                            setTasks((prev) =>
                              prev.map((item, i) =>
                                i === idx ? { ...item, command: e.target.value } : item
                              )
                            )
                          }
                          placeholder={t.projectForm.taskCmdPlaceholder}
                          className="col-span-4 h-8 font-mono-code text-xs bg-[var(--bg-surface)]"
                        />
                        <Input
                          type="number"
                          value={task.port ?? ""}
                          onChange={(e) =>
                            setTasks((prev) =>
                              prev.map((item, i) =>
                                i === idx
                                  ? {
                                      ...item,
                                      port: e.target.value ? Number(e.target.value) : null,
                                    }
                                  : item
                              )
                            )
                          }
                          placeholder={t.projectForm.portPlaceholder}
                          className="col-span-2 h-8 font-mono-code text-xs bg-[var(--bg-surface)]"
                        />
                        <div className="col-span-1 flex justify-end">
                          <Button
                            size="iconSm"
                            variant="ghost"
                            onClick={() => setTasks((prev) => prev.filter((_, i) => i !== idx))}
                          >
                            <Trash2 className="h-3.5 w-3.5 text-[var(--status-danger)]" />
                          </Button>
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            </div>
          )}

          {activeTab === "build" && (
            <div className="space-y-4">
              <div className="grid grid-cols-12 gap-3">
                <div className="col-span-5">
                  <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.buildCommandPreset}
                  </label>
                  <Select
                    value={selectedBuildPresetValue}
                    onChange={(e) => {
                      if (e.target.value !== "__custom__") {
                        setBuildCommand(e.target.value);
                      }
                    }}
                    className="text-xs"
                  >
                    {buildPresets.map((preset) => (
                      <option key={preset.command} value={preset.command}>
                        {preset.label}
                      </option>
                    ))}
                    <option value="__custom__">{t.projectForm.customCommandOption}</option>
                  </Select>
                </div>
                <div className="col-span-7">
                  <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.buildCommand}
                  </label>
                  <Input
                    value={buildCommand}
                    onChange={(e) => setBuildCommand(e.target.value)}
                    placeholder={t.projectForm.buildCommandPlaceholder}
                    className="font-mono-code text-xs"
                  />
                </div>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.buildWorkDir}
                  </label>
                  <Input
                    value={buildWorkDir}
                    onChange={(e) => setBuildWorkDir(e.target.value)}
                    placeholder={t.projectForm.buildWorkDirPlaceholder}
                    className="font-mono-code text-xs"
                  />
                </div>
                <div>
                  <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.buildOutputDir}
                  </label>
                  <Input
                    value={buildOutputDir}
                    onChange={(e) => setBuildOutputDir(e.target.value)}
                    placeholder="dist"
                    className="font-mono-code text-xs"
                  />
                  <div className="mt-1.5 flex flex-wrap gap-1.5">
                    {COMMON_OUTPUT_DIRS.map((dir) => (
                      <button
                        key={dir}
                        type="button"
                        onClick={() => setBuildOutputDir(dir)}
                        className={`rounded-full px-2.5 py-0.5 font-mono-code text-[10.5px] cursor-pointer transition-colors ${
                          buildOutputDir === dir
                            ? "bg-[var(--brand)] text-white"
                            : "bg-[var(--bg-surface-subtle)] text-[var(--text-secondary)] hover:bg-[var(--bg-surface-hover)]"
                        }`}
                      >
                        {dir}
                      </button>
                    ))}
                  </div>
                </div>
              </div>

              <div>
                <div className="mb-1.5 flex items-center justify-between">
                  <label className="text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.buildEnvVars}
                  </label>
                  <Button
                    size="xs"
                    variant="ghost"
                    onClick={() => setBuildEnvPairs((prev) => [...prev, { key: "", value: "" }])}
                  >
                    <Plus className="h-3 w-3" /> {t.projectForm.addVar}
                  </Button>
                </div>
                {buildEnvPairs.length > 0 && (
                  <div className="space-y-2">
                    {buildEnvPairs.map((pair, idx) => (
                      <div key={idx} className="flex items-center gap-2">
                        <Input
                          value={pair.key}
                          onChange={(e) =>
                            setBuildEnvPairs((prev) =>
                              prev.map((item, i) =>
                                i === idx ? { ...item, key: e.target.value } : item
                              )
                            )
                          }
                          placeholder="NODE_ENV"
                          className="w-40 font-mono-code text-xs h-8.5"
                        />
                        <Input
                          value={pair.value}
                          onChange={(e) =>
                            setBuildEnvPairs((prev) =>
                              prev.map((item, i) =>
                                i === idx ? { ...item, value: e.target.value } : item
                              )
                            )
                          }
                          placeholder="production"
                          className="flex-1 font-mono-code text-xs h-8.5"
                        />
                        <Button
                          size="iconSm"
                          variant="ghost"
                          onClick={() =>
                            setBuildEnvPairs((prev) => prev.filter((_, i) => i !== idx))
                          }
                        >
                          <Trash2 className="h-3.5 w-3.5 text-[var(--status-danger)]" />
                        </Button>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            </div>
          )}

          {activeTab === "tools" && (
            <div className="space-y-4">
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <div>
                  <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.defaultEditor}
                  </label>
                  <div className="flex items-center gap-2">
                    <Select
                      value={
                        ["", "code", "trae", "cursor", "windsurf", "zed", "webstorm", "subl"].includes(
                          defaultEditor
                        )
                          ? defaultEditor
                          : "__custom__"
                      }
                      onChange={(e) => {
                        if (e.target.value !== "__custom__") {
                          setDefaultEditor(e.target.value);
                        }
                      }}
                      className="w-36 text-xs"
                    >
                      <option value="">{t.settings.navGeneral}</option>
                      <option value="code">VS Code</option>
                      <option value="trae">Trae</option>
                      <option value="cursor">Cursor</option>
                      <option value="windsurf">Windsurf</option>
                      <option value="zed">Zed</option>
                      <option value="webstorm">WebStorm</option>
                      <option value="subl">Sublime Text</option>
                      <option value="__custom__">{t.settings.editorCustom}</option>
                    </Select>
                    <Input
                      value={defaultEditor}
                      onChange={(e) => setDefaultEditor(e.target.value)}
                      placeholder="code / trae / cursor"
                      className="flex-1 font-mono-code text-xs"
                    />
                  </div>
                </div>
                <div>
                  <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                    {t.projectForm.editorOpenMode}
                  </label>
                  <Select
                    value={editorOpenMode}
                    onChange={(e) => setEditorOpenMode(e.target.value)}
                  >
                    <option value="workspace">{t.projectForm.openModeWorkspace}</option>
                    <option value="new-window">{t.projectForm.openModeNewWindow}</option>
                  </Select>
                </div>
              </div>
              <div>
                <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                  {t.projectForm.defaultBrowser}
                </label>
                <div className="flex items-center gap-2">
                  <Select
                    value={
                      ["", "chrome", "msedge", "firefox", "Safari", "arc"].includes(defaultBrowser)
                        ? defaultBrowser
                        : "__custom__"
                    }
                    onChange={(e) => {
                      if (e.target.value !== "__custom__") {
                        setDefaultBrowser(e.target.value);
                      }
                    }}
                    className="w-44 text-xs"
                  >
                    <option value="">{t.settings.browserSystemDefault}</option>
                    <option value="chrome">Google Chrome</option>
                    <option value="msedge">Microsoft Edge</option>
                    <option value="firefox">Firefox</option>
                    <option value="Safari">Safari</option>
                    <option value="arc">Arc</option>
                    <option value="__custom__">{t.settings.browserCustom}</option>
                  </Select>
                  <Input
                    value={defaultBrowser}
                    onChange={(e) => setDefaultBrowser(e.target.value)}
                    placeholder={t.settings.browserSystemDefault}
                    className="flex-1 font-mono-code text-xs"
                  />
                </div>
              </div>
            </div>
          )}
        </div>
      </form>
    </ModalDialog>
  );
}
