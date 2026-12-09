import { useAppStore } from "@/stores/useAppStore";
import type { AppLanguage, ResolvedLanguage } from "@/types";
import { zhMessages, type Messages } from "./zh";
import { enMessages } from "./en";

export function detectSystemLanguage(): ResolvedLanguage {
  if (typeof navigator === "undefined") return "zh-CN";
  const candidates =
    Array.isArray(navigator.languages) && navigator.languages.length > 0
      ? navigator.languages
      : [navigator.language];
  for (const raw of candidates) {
    const lower = (raw ?? "").toLowerCase();
    if (!lower) continue;
    if (lower.startsWith("zh")) return "zh-CN";
    return "en-US";
  }
  return "zh-CN";
}

export function resolveLanguage(setting: AppLanguage | string | undefined): ResolvedLanguage {
  if (setting === "zh-CN" || setting === "en-US") return setting;
  return detectSystemLanguage();
}

export function getMessages(lang: AppLanguage): Messages {
  return resolveLanguage(lang) === "en-US" ? enMessages : zhMessages;
}

export function interpolate(
  template: string,
  params?: Record<string, string | number>
): string {
  if (!params) return template;
  return template.replace(/\{(\w+)\}/g, (_, key) =>
    params[key] !== undefined ? String(params[key]) : `{${key}}`
  );
}

export function useI18n() {
  const languageSetting = useAppStore((s) => s.settings.language);
  const systemLanguage = detectSystemLanguage();
  const language = resolveLanguage(languageSetting);
  const messages = language === "en-US" ? enMessages : zhMessages;
  return {
    languageSetting,
    language,
    systemLanguage,
    t: messages,
    fmt: interpolate,
  };
}
