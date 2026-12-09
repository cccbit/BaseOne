import { useState } from "react";
import { Check, FolderSearch, Loader2 } from "lucide-react";
import { api } from "@/services/api";
import { useAppStore } from "@/stores/useAppStore";
import { useProjectStore } from "@/stores/useProjectStore";
import { useEnvStore } from "@/stores/useEnvStore";
import { useI18n } from "@/i18n";
import type { ScannedProjectCandidate } from "@/types";
import { extractErrorMessage } from "@/utils/format";
import { Badge, Button, Input, ModalDialog } from "@/components/ui/primitives";

interface ScanDirectoryDialogProps {
  open: boolean;
  onClose: () => void;
}

export function ScanDirectoryDialog({ open, onClose }: ScanDirectoryDialogProps) {
  const notify = useAppStore((s) => s.notify);
  const createProject = useProjectStore((s) => s.createProject);
  const { t, fmt } = useI18n();

  const [rootPath, setRootPath] = useState("");
  const [depth, setDepth] = useState("3");
  const [scanning, setScanning] = useState(false);
  const [importing, setImporting] = useState(false);
  const [candidates, setCandidates] = useState<ScannedProjectCandidate[]>([]);
  const [selectedPaths, setSelectedPaths] = useState<Record<string, boolean>>({});

  const handlePickAndScan = async () => {
    const dir = await api.pickDirectory(t.scanDialog.chooseDir);
    if (!dir) return;
    setRootPath(dir);
    await handleScan(dir);
  };

  const handleScan = async (target = rootPath) => {
    if (!target.trim()) return;
    setScanning(true);
    try {
      const results = await api.scanProjectsInDirectory(target.trim(), Number(depth) || 3);
      setCandidates(results);
      const initialSel: Record<string, boolean> = {};
      for (const item of results) {
        if (!item.alreadyAdded) {
          initialSel[item.path] = true;
        }
      }
      setSelectedPaths(initialSel);
      if (results.length === 0) {
        notify("info", t.scanDialog.noneFoundTitle, t.scanDialog.noneFoundDesc);
      }
    } catch (err) {
      notify("error", t.common.failed, extractErrorMessage(err));
    } finally {
      setScanning(false);
    }
  };

  const selectedList = candidates.filter((c) => !c.alreadyAdded && selectedPaths[c.path]);

  const handleImport = async () => {
    if (selectedList.length === 0) return;
    setImporting(true);
    let added = 0;
    try {
      for (const item of selectedList) {
        try {
          const detected = await api.detectProjectDirectory(item.path);
          await createProject({
            name: detected.name,
            path: detected.path,
            projectType: detected.projectType,
            techStack: detected.techStack,
            packageManager: detected.packageManager,
            startCommand: detected.startCommand,
            buildCommand: detected.buildCommand,
            buildOutputDir: detected.buildOutputDir,
            defaultPort: detected.defaultPort,
            localUrl: detected.localUrl,
            envFile: detected.envFile,
            requiredRuntimes: detected.requiredRuntimes,
            tasks: detected.suggestedTasks,
          });
          added++;
        } catch {
          // skip failed entry
        }
      }
      useEnvStore.getState().fetchCompatibility();
      notify(
        "success",
        t.scanDialog.importDoneTitle,
        fmt(t.scanDialog.importDoneDesc, { count: added })
      );
      onClose();
    } finally {
      setImporting(false);
    }
  };

  return (
    <ModalDialog
      open={open}
      onClose={onClose}
      title={t.scanDialog.title}
      widthClass="w-[min(680px,calc(100vw-32px))]"
      footer={
        <>
          <Button variant="secondary" onClick={onClose}>
            {t.common.cancel}
          </Button>
          <Button
            variant="primary"
            onClick={handleImport}
            disabled={selectedList.length === 0 || importing}
          >
            {importing
              ? t.scanDialog.importing
              : fmt(t.scanDialog.importSelected, { count: selectedList.length })}
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        <div className="flex items-center gap-2">
          <Input
            value={rootPath}
            onChange={(e) => setRootPath(e.target.value)}
            placeholder={t.scanDialog.placeholder}
            className="font-mono-code text-xs flex-1"
          />
          <Input
            type="number"
            min={1}
            max={4}
            value={depth}
            onChange={(e) => setDepth(e.target.value)}
            className="w-16 text-xs text-center"
          />
          <Button variant="secondary" size="sm" onClick={handlePickAndScan}>
            <FolderSearch className="h-3.5 w-3.5" />
            {t.scanDialog.chooseDir}
          </Button>
          <Button
            variant="primary"
            size="sm"
            onClick={() => handleScan()}
            disabled={!rootPath.trim() || scanning}
          >
            {scanning ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : t.scanDialog.startScan}
          </Button>
        </div>

        <div className="space-y-2 max-h-[340px] overflow-y-auto baseone-scroll">
          {candidates.length === 0 ? (
            <div className="rounded-2xl bg-[var(--bg-surface-subtle)] px-4 py-10 text-center text-xs text-[var(--text-muted)]">
              {t.scanDialog.emptyHint}
            </div>
          ) : (
            candidates.map((item) => {
              const checked = !!selectedPaths[item.path];
              return (
                <div
                  key={item.path}
                  onClick={() => {
                    if (item.alreadyAdded) return;
                    setSelectedPaths((prev) => ({
                      ...prev,
                      [item.path]: !prev[item.path],
                    }));
                  }}
                  className={`flex items-center justify-between gap-3 rounded-2xl px-4 py-3 transition-colors ${
                    item.alreadyAdded
                      ? "bg-[var(--bg-surface-subtle)] opacity-55 cursor-default"
                      : checked
                      ? "bg-[var(--brand-soft)] ring-1 ring-[var(--brand)]/40 cursor-pointer"
                      : "bg-[var(--bg-surface-subtle)] hover:bg-[var(--bg-surface-hover)] cursor-pointer"
                  }`}
                >
                  <div className="flex items-center gap-3 min-w-0">
                    <div
                      className={`flex h-4.5 w-4.5 shrink-0 items-center justify-center rounded-full border ${
                        item.alreadyAdded
                          ? "border-[var(--border-strong)] bg-[var(--bg-surface)]"
                          : checked
                          ? "border-[var(--brand)] bg-[var(--brand)] text-white"
                          : "border-[var(--border-strong)] bg-[var(--bg-surface)]"
                      }`}
                    >
                      {(checked || item.alreadyAdded) && <Check className="h-3 w-3" />}
                    </div>
                    <div className="min-w-0">
                      <div className="flex items-center gap-2">
                        <span className="text-[13px] font-medium text-[var(--text-primary)] truncate">
                          {item.name}
                        </span>
                        <Badge variant="brand">
                          {t.projectTypes[item.projectType] ?? item.projectType}
                        </Badge>
                        {item.packageManager && (
                          <Badge variant="neutral">{item.packageManager}</Badge>
                        )}
                      </div>
                      <div className="mt-0.5 truncate font-mono-code text-[11px] text-[var(--text-muted)]">
                        {item.path}
                      </div>
                    </div>
                  </div>
                  {item.alreadyAdded && (
                    <Badge variant="success">{t.scanDialog.alreadyAdded}</Badge>
                  )}
                </div>
              );
            })
          )}
        </div>
      </div>
    </ModalDialog>
  );
}
