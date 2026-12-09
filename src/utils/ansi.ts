export interface AnsiSegment {
  text: string;
  className?: string;
}

const ANSI_COLOR_MAP: Record<number, string> = {
  30: "text-zinc-500",
  31: "text-red-500",
  32: "text-emerald-500",
  33: "text-amber-500",
  34: "text-blue-500",
  35: "text-purple-500",
  36: "text-cyan-500",
  37: "text-zinc-200",
  90: "text-zinc-400",
  91: "text-red-400",
  92: "text-emerald-400",
  93: "text-amber-400",
  94: "text-blue-400",
  95: "text-purple-400",
  96: "text-cyan-400",
  97: "text-white",
};

// 轻量 ANSI SGR 颜色片段解析，用于开发服务器彩色日志渲染
export function parseAnsiSegments(input: string): AnsiSegment[] {
  const regex = /\x1b\[([0-9;]*)m/g;
  const segments: AnsiSegment[] = [];
  let lastIndex = 0;
  let currentColor: string | undefined;
  let isBold = false;

  let match: RegExpExecArray | null;
  while ((match = regex.exec(input)) !== null) {
    if (match.index > lastIndex) {
      const chunk = input.slice(lastIndex, match.index);
      const cls = [currentColor, isBold ? "font-semibold" : ""].filter(Boolean).join(" ");
      segments.push({ text: chunk, className: cls || undefined });
    }

    const codes = match[1]
      .split(";")
      .map((s) => (s === "" ? 0 : parseInt(s, 10)))
      .filter((n) => !Number.isNaN(n));

    for (const code of codes) {
      if (code === 0) {
        currentColor = undefined;
        isBold = false;
      } else if (code === 1) {
        isBold = true;
      } else if (code === 22) {
        isBold = false;
      } else if (code === 39) {
        currentColor = undefined;
      } else if (ANSI_COLOR_MAP[code]) {
        currentColor = ANSI_COLOR_MAP[code];
      }
    }

    lastIndex = regex.lastIndex;
  }

  if (lastIndex < input.length) {
    const cls = [currentColor, isBold ? "font-semibold" : ""].filter(Boolean).join(" ");
    segments.push({ text: input.slice(lastIndex), className: cls || undefined });
  }

  return segments.length > 0 ? segments : [{ text: input }];
}

export function stripAnsi(input: string): string {
  return input.replace(/\x1b\[[0-9;]*[a-zA-Z]/g, "");
}
