import { useEffect, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Copy,
  ExternalLink,
  HelpCircle,
  Info,
  RefreshCw,
  ShieldAlert,
  XCircle,
} from "lucide-react";
import { api } from "@/services/api";
import { useEnvStore } from "@/stores/useEnvStore";
import { useAppStore } from "@/stores/useAppStore";
import { useI18n } from "@/i18n";
import type { EnvironmentInfo } from "@/types";
import { extractErrorMessage, formatDateTime } from "@/utils/format";
import { Badge, Button, Card, ModalDialog } from "@/components/ui/primitives";

export function EnvironmentsPage() {
  const environments = useEnvStore((s) => s.environments);
  const compatibility = useEnvStore((s) => s.compatibility);
  const loading = useEnvStore((s) => s.loading);
  const refreshing = useEnvStore((s) => s.refreshing);
  const fetchEnvironments = useEnvStore((s) => s.fetchEnvironments);
  const refreshEnvironments = useEnvStore((s) => s.refreshEnvironments);
  const notify = useAppStore((s) => s.notify);
  const { t, fmt } = useI18n();

  const [guideEnv, setGuideEnv] = useState<EnvironmentInfo | null>(null);
  const [phaseFilter, setPhaseFilter] = useState<"all" | "1" | "2">("all");

  useEffect(() => {
    if (environments.length === 0) {
      fetchEnvironments();
    }
  }, [environments.length, fetchEnvironments]);

  const visibleEnvs = environments.filter((e) => {
    if (phaseFilter === "1") return e.phase === 1;
    if (phaseFilter === "2") return e.phase === 2;
    return true;
  });

  return (
    <div className="mx-auto w-full max-w-[1800px] space-y-4 pb-4">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <h1 className="text-[22px] font-semibold tracking-tight text-[var(--text-primary)] m-0">
          {t.environments.title}
        </h1>

        <div className="flex items-center gap-3">
          {environments[0]?.checkedAt && (
            <span className="text-xs text-[var(--text-muted)]">
              {t.environments.lastChecked} {formatDateTime(environments[0].checkedAt)}
            </span>
          )}
          <Button
            size="sm"
            variant="primary"
            onClick={refreshEnvironments}
            disabled={refreshing || loading}
          >
            <RefreshCw className={`h-3.5 w-3.5 ${refreshing ? "animate-spin" : ""}`} />
            {refreshing ? t.environments.checking : t.environments.recheck}
          </Button>
        </div>
      </div>

      <div className="flex items-center gap-1.5 rounded-full bg-[var(--bg-surface)] p-1.5 shadow-[var(--shadow-card)] w-fit">
        {(
          [
            ["all", fmt(t.environments.filterAll, { count: environments.length })],
            ["1", t.environments.filterCore],
            ["2", t.environments.filterExtended],
          ] as const
        ).map(([key, label]) => (
          <button
            key={key}
            type="button"
            onClick={() => setPhaseFilter(key)}
            className={`rounded-full px-3.5 py-1 text-xs font-medium transition-colors cursor-pointer ${
              phaseFilter === key
                ? "bg-[var(--brand-soft)] text-[var(--brand)] font-semibold"
                : "text-[var(--text-secondary)] hover:bg-[var(--bg-surface-subtle)]"
            }`}
          >
            {label}
          </button>
        ))}
      </div>

      {loading && environments.length === 0 ? (
        <Card className="p-10 text-center text-xs text-[var(--text-muted)]">
          {t.environments.loading}
        </Card>
      ) : (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(240px,1fr))] gap-4">
          {visibleEnvs.map((env) => (
            <Card
              key={env.id}
              className="flex flex-col justify-between gap-4 p-5 hover:shadow-[var(--shadow-card-hover)]"
            >
              <div className="flex items-start justify-between gap-2">
                <div className="flex items-center gap-2.5">
                  <span
                    className={`flex h-9 w-9 shrink-0 items-center justify-center rounded-full ${
                      env.installed && env.healthy
                        ? "bg-[var(--status-success-bg)] text-[var(--status-success)]"
                        : env.installed
                        ? "bg-[var(--status-warning-bg)] text-[var(--status-warning)]"
                        : "bg-[var(--status-danger-bg)] text-[var(--status-danger)]"
                    }`}
                  >
                    {env.installed && env.healthy ? (
                      <CheckCircle2 className="h-4.5 w-4.5" />
                    ) : env.installed ? (
                      <AlertTriangle className="h-4.5 w-4.5" />
                    ) : (
                      <XCircle className="h-4.5 w-4.5" />
                    )}
                  </span>
                  <div>
                    <div className="text-[14px] font-semibold text-[var(--text-primary)]">
                      {env.name}
                    </div>
                    <div className="text-[11px] text-[var(--text-muted)]">{env.category}</div>
                  </div>
                </div>

                {env.installed && env.healthy ? (
                  <Badge variant="success">{t.environments.statusOk}</Badge>
                ) : env.installed ? (
                  <Badge variant="warning">{t.environments.statusError}</Badge>
                ) : (
                  <Badge variant="danger">{t.environments.statusMissing}</Badge>
                )}
              </div>

              <div>
                <div className="font-mono-code text-[20px] font-semibold tracking-tight text-[var(--text-primary)]">
                  {env.version ? `v${env.version}` : "—"}
                </div>
                <div
                  className="mt-1 truncate font-mono-code text-[11px] text-[var(--text-muted)]"
                  title={env.executablePath || t.environments.notInPath}
                >
                  {env.executablePath || t.environments.notInPath}
                </div>
              </div>

              <div className="flex items-center justify-between gap-2 pt-1">
                <span className="text-[11px] text-[var(--text-muted)]">
                  {env.multipleVersions
                    ? fmt(t.environments.multiPaths, { count: env.detectedPaths.length })
                    : env.pathConfigured
                    ? t.environments.pathOk
                    : t.environments.pathNeeded}
                </span>
                <Button size="xs" variant="secondary" onClick={() => setGuideEnv(env)}>
                  {env.installed ? t.environments.details : t.environments.installGuide}
                </Button>
              </div>
            </Card>
          ))}
        </div>
      )}

      {/* Compatibility List */}
      <Card className="p-5">
        <div className="flex items-center justify-between pb-3.5">
          <h2 className="text-[14px] font-semibold text-[var(--text-primary)] m-0">
            {t.environments.compatTitle}
          </h2>
          <Badge variant="neutral">{compatibility.length}</Badge>
        </div>

        {compatibility.length === 0 ? (
          <div className="rounded-2xl bg-[var(--bg-surface-subtle)] py-8 text-center text-xs text-[var(--text-muted)]">
            {t.environments.compatEmpty}
          </div>
        ) : (
          <div className="space-y-2.5">
            {compatibility.map((item) => (
              <div
                key={item.projectId}
                className="flex flex-wrap items-center justify-between gap-3 rounded-2xl bg-[var(--bg-surface-subtle)] px-4 py-3"
              >
                <div className="space-y-1">
                  <div className="text-[13.5px] font-semibold text-[var(--text-primary)]">
                    {item.projectName}
                  </div>
                  <div className="flex flex-wrap items-center gap-2 text-[11.5px] text-[var(--text-secondary)]">
                    {item.checks.length === 0 ? (
                      <span className="text-[var(--text-muted)]">
                        {t.environments.noVersionDeclared}
                      </span>
                    ) : (
                      item.checks.map((chk, idx) => (
                        <span key={idx} className="inline-flex items-center gap-1">
                          {chk.status === "satisfied" ? (
                            <CheckCircle2 className="h-3.5 w-3.5 text-[var(--status-success)]" />
                          ) : chk.status === "missing" ? (
                            <XCircle className="h-3.5 w-3.5 text-[var(--status-danger)]" />
                          ) : chk.status === "incompatible" ? (
                            <AlertTriangle className="h-3.5 w-3.5 text-[var(--status-warning)]" />
                          ) : (
                            <HelpCircle className="h-3.5 w-3.5 text-[var(--text-muted)]" />
                          )}
                          <span>{chk.message}</span>
                        </span>
                      ))
                    )}
                  </div>
                </div>

                {item.overallStatus === "satisfied" ? (
                  <Badge variant="success">{t.environments.compatSatisfied}</Badge>
                ) : item.overallStatus === "missing" ? (
                  <Badge variant="danger">{t.environments.compatMissing}</Badge>
                ) : item.overallStatus === "incompatible" ? (
                  <Badge variant="warning">{t.environments.compatIncompatible}</Badge>
                ) : (
                  <Badge variant="neutral">{t.environments.compatUnknown}</Badge>
                )}
              </div>
            ))}
          </div>
        )}
      </Card>

      <ModalDialog
        open={!!guideEnv}
        onClose={() => setGuideEnv(null)}
        title={guideEnv ? fmt(t.environments.guideTitle, { name: guideEnv.name }) : ""}
        widthClass="w-[560px]"
        footer={
          <>
            <Button variant="secondary" onClick={() => setGuideEnv(null)}>
              {t.common.close}
            </Button>
            {guideEnv && (
              <Button
                variant="primary"
                onClick={() =>
                  api
                    .openLocalUrl(guideEnv.installGuide.officialUrl)
                    .catch((e) => notify("error", t.common.failed, extractErrorMessage(e)))
                }
              >
                <ExternalLink className="h-3.5 w-3.5" />
                {t.environments.visitOfficial}
              </Button>
            )}
          </>
        }
      >
        {guideEnv && (
          <div className="space-y-4 text-xs">
            <div className="grid grid-cols-2 gap-3 rounded-2xl bg-[var(--bg-surface-subtle)] p-4">
              <div>
                <div className="text-[11px] text-[var(--text-muted)]">
                  {t.environments.recommendedVersion}
                </div>
                <div className="mt-0.5 font-semibold text-[var(--text-primary)]">
                  {guideEnv.installGuide.recommendedVersion}
                </div>
              </div>
              <div>
                <div className="text-[11px] text-[var(--text-muted)]">
                  {t.environments.installSource}
                </div>
                <div className="mt-0.5 font-semibold text-[var(--text-primary)]">
                  {guideEnv.installGuide.installSource}
                </div>
              </div>
            </div>

            {guideEnv.detectedPaths.length > 0 && (
              <div>
                <div className="mb-1.5 font-medium text-[var(--text-secondary)]">
                  {fmt(t.environments.detectedPathsTitle, {
                    count: guideEnv.detectedPaths.length,
                  })}
                </div>
                <div className="space-y-1.5 rounded-2xl bg-[var(--bg-surface-subtle)] p-3 font-mono-code text-[11px]">
                  {guideEnv.detectedPaths.map((p, i) => (
                    <div key={p} className="flex items-center justify-between gap-2">
                      <span className="truncate">{p}</span>
                      {i === 0 && <Badge variant="success">{t.environments.primaryPath}</Badge>}
                    </div>
                  ))}
                </div>
              </div>
            )}

            <div className="flex items-start gap-2.5 rounded-2xl bg-[var(--brand-soft)] p-3.5 text-[var(--text-secondary)]">
              <Info className="h-4 w-4 text-[var(--brand)] shrink-0 mt-0.5" />
              <div>{guideEnv.installGuide.platformNote}</div>
            </div>

            {guideEnv.installGuide.requiresAdmin && (
              <div className="flex items-start gap-2.5 rounded-2xl bg-[var(--status-warning-bg)] p-3.5 text-[var(--status-warning)]">
                <ShieldAlert className="h-4 w-4 shrink-0 mt-0.5" />
                <div>{t.environments.adminWarning}</div>
              </div>
            )}

            {guideEnv.installGuide.suggestedCommand && (
              <div>
                <div className="mb-1.5 font-medium text-[var(--text-secondary)]">
                  {t.environments.suggestedCmd}
                </div>
                <div className="flex items-center justify-between gap-2 rounded-2xl bg-[var(--log-bg)] px-4 py-3 text-[var(--log-fg)]">
                  <code className="font-mono-code text-[11.5px] break-all">
                    {guideEnv.installGuide.suggestedCommand}
                  </code>
                  <Button
                    size="xs"
                    variant="ghost"
                    className="text-slate-300 hover:bg-slate-800 hover:text-white shrink-0"
                    onClick={() => {
                      navigator.clipboard.writeText(guideEnv.installGuide.suggestedCommand!);
                      notify("info", t.environments.cmdCopied);
                    }}
                  >
                    <Copy className="h-3.5 w-3.5" /> {t.common.copy}
                  </Button>
                </div>
              </div>
            )}

            <div>
              <div className="mb-1.5 font-medium text-[var(--text-secondary)]">
                {t.environments.operationPlan}
              </div>
              <ol className="list-decimal space-y-1 pl-4 text-[var(--text-secondary)]">
                {guideEnv.installGuide.operationPlan.map((step, i) => (
                  <li key={i}>{step}</li>
                ))}
              </ol>
            </div>
          </div>
        )}
      </ModalDialog>
    </div>
  );
}
