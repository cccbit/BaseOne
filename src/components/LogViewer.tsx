import { useEffect, useMemo, useRef, useState } from "react";
import { Copy, Download, Pause, Play, Search, Trash2, X } from "lucide-react";
import type { RuntimeLogLine } from "@/types";
import { useI18n } from "@/i18n";
import { parseAnsiSegments, stripAnsi } from "@/utils/ansi";
import { formatTimeOnly } from "@/utils/format";

interface LogViewerProps {
  logs: RuntimeLogLine[];
  title?: string;
  emptyText?: string;
  onClear?: () => void;
  onExport?: () => void;
  onCopySuccess?: () => void;
  className?: string;
}

export function LogViewer({
  logs,
  title,
  emptyText,
  onClear,
  onExport,
  onCopySuccess,
  className = "",
}: LogViewerProps) {
  const { t } = useI18n();
  const [autoScroll, setAutoScroll] = useState(true);
  const [searchTerm, setSearchTerm] = useState("");
  const [streamFilter, setStreamFilter] = useState<"all" | "stdout" | "stderr">("all");
  const containerRef = useRef<HTMLDivElement | null>(null);

  const resolvedTitle = title ?? t.logViewer.defaultTitle;
  const resolvedEmpty = emptyText ?? t.logViewer.defaultEmpty;

  const filteredLogs = useMemo(() => {
    const q = searchTerm.trim().toLowerCase();
    return logs.filter((entry) => {
      if (streamFilter !== "all" && entry.stream !== streamFilter) {
        return false;
      }
      if (!q) return true;
      return stripAnsi(entry.line).toLowerCase().includes(q);
    });
  }, [logs, searchTerm, streamFilter]);

  useEffect(() => {
    if (!autoScroll) return;
    const el = containerRef.current;
    if (el) {
      el.scrollTop = el.scrollHeight;
    }
  }, [filteredLogs.length, autoScroll]);

  const handleCopyAll = async () => {
    const text = filteredLogs
      .map(
        (l) =>
          `[${formatTimeOnly(l.timestamp)}] [${l.stream.toUpperCase()}] ${stripAnsi(l.line)}`
      )
      .join("\n");
    try {
      await navigator.clipboard.writeText(text);
      onCopySuccess?.();
    } catch {
      // ignore
    }
  };

  return (
    <div
      className={`flex flex-col overflow-hidden rounded-[22px] bg-[var(--log-bg)] text-[var(--log-fg)] shadow-[var(--shadow-card)] ${className}`}
    >
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--log-border)] bg-[var(--log-surface)] px-4 py-3 shrink-0">
        <div className="flex items-center gap-2.5 min-w-0">
          <span className="text-xs font-semibold text-slate-100 truncate">{resolvedTitle}</span>
          <span className="rounded-full bg-white/8 px-2.5 py-0.5 text-[11px] text-slate-400 font-mono-code">
            {filteredLogs.length} {t.common.lines}
          </span>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div className="relative flex items-center">
            <Search className="pointer-events-none absolute left-2.5 h-3.5 w-3.5 text-slate-400" />
            <input
              type="text"
              value={searchTerm}
              onChange={(e) => setSearchTerm(e.target.value)}
              placeholder={t.logViewer.searchPlaceholder}
              className="h-7.5 w-40 rounded-full border border-white/10 bg-black/25 pl-8 pr-6 text-xs text-slate-100 placeholder:text-slate-500 focus:border-blue-500 focus:outline-none"
            />
            {searchTerm && (
              <button
                type="button"
                onClick={() => setSearchTerm("")}
                className="absolute right-2 text-slate-400 hover:text-slate-200 cursor-pointer"
                aria-label={t.logViewer.clearSearch}
              >
                <X className="h-3 w-3" />
              </button>
            )}
          </div>

          <div className="flex items-center rounded-full bg-black/25 p-0.5 text-[11px]">
            {(["all", "stdout", "stderr"] as const).map((mode) => (
              <button
                key={mode}
                type="button"
                onClick={() => setStreamFilter(mode)}
                className={`rounded-full px-2.5 py-0.5 cursor-pointer transition-colors ${
                  streamFilter === mode
                    ? "bg-blue-600 text-white"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                {mode === "all" ? t.common.all : mode}
              </button>
            ))}
          </div>

          <button
            type="button"
            onClick={() => setAutoScroll((v) => !v)}
            className="inline-flex h-7.5 items-center gap-1 rounded-full bg-white/8 px-2.5 text-[11px] text-slate-200 hover:bg-white/14 cursor-pointer"
            title={autoScroll ? t.logViewer.pauseTitle : t.logViewer.resumeTitle}
          >
            {autoScroll ? (
              <>
                <Pause className="h-3 w-3" />
                <span>{t.logViewer.scroll}</span>
              </>
            ) : (
              <>
                <Play className="h-3 w-3 text-amber-400" />
                <span className="text-amber-300">{t.logViewer.paused}</span>
              </>
            )}
          </button>

          <button
            type="button"
            onClick={handleCopyAll}
            title={t.logViewer.copyTitle}
            className="flex h-7.5 w-7.5 items-center justify-center rounded-full bg-white/8 text-slate-300 hover:bg-white/14 hover:text-white cursor-pointer"
          >
            <Copy className="h-3.5 w-3.5" />
          </button>

          {onExport && (
            <button
              type="button"
              onClick={onExport}
              title={t.logViewer.exportTitle}
              className="flex h-7.5 w-7.5 items-center justify-center rounded-full bg-white/8 text-slate-300 hover:bg-white/14 hover:text-white cursor-pointer"
            >
              <Download className="h-3.5 w-3.5" />
            </button>
          )}

          {onClear && (
            <button
              type="button"
              onClick={onClear}
              title={t.logViewer.clearTitle}
              className="flex h-7.5 w-7.5 items-center justify-center rounded-full bg-white/8 text-slate-300 hover:bg-red-500/20 hover:text-red-300 cursor-pointer"
            >
              <Trash2 className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
      </div>

      <div
        ref={containerRef}
        onScroll={(e) => {
          const el = e.currentTarget;
          const atBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 36;
          if (!atBottom && autoScroll) {
            setAutoScroll(false);
          }
        }}
        className="baseone-scroll flex-1 overflow-y-auto px-4 py-3 font-mono-code text-[12px] leading-[1.65]"
      >
        {filteredLogs.length === 0 ? (
          <div className="flex h-full min-h-[180px] items-center justify-center text-xs text-slate-500">
            {resolvedEmpty}
          </div>
        ) : (
          filteredLogs.map((entry) => {
            const segments = parseAnsiSegments(entry.line);
            const streamBadge =
              entry.stream === "stderr"
                ? "text-red-400"
                : entry.stream === "system"
                ? "text-blue-400"
                : "text-slate-500";
            return (
              <div
                key={`${entry.seq}-${entry.timestamp}`}
                className="flex items-start gap-2.5 py-0.5 hover:bg-white/5 rounded-lg px-2 -mx-2"
              >
                <span className="w-[62px] shrink-0 select-none text-[11px] text-slate-500">
                  {formatTimeOnly(entry.timestamp)}
                </span>
                <span
                  className={`w-[34px] shrink-0 select-none text-[10px] uppercase font-medium ${streamBadge}`}
                >
                  {entry.stream === "system" ? "SYS" : entry.stream === "stderr" ? "ERR" : "OUT"}
                </span>
                <span
                  className={`min-w-0 flex-1 whitespace-pre-wrap break-all ${
                    entry.stream === "stderr"
                      ? "text-red-300"
                      : entry.stream === "system"
                      ? "text-blue-300"
                      : "text-slate-200"
                  }`}
                >
                  {segments.map((seg, idx) => (
                    <span key={idx} className={seg.className}>
                      {seg.text}
                    </span>
                  ))}
                </span>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
