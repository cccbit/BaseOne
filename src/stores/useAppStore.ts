import { create } from "zustand";
import { resolveLanguage } from "@/i18n";
import type { AppLanguage, AppSettings, CloseBehavior, NavPage } from "@/types";
import { api } from "@/services/api";

export interface ToastItem {
  id: string;
  kind: "success" | "error" | "info" | "warning";
  title: string;
  description?: string;
}

function getInitialLanguage(): AppLanguage {
  try {
    const saved = localStorage.getItem("baseone-language");
    if (saved === "system" || saved === "en-US" || saved === "zh-CN") return saved;
  } catch {
    // ignore
  }
  return "system";
}

function normalizeLanguage(raw: string | undefined): AppLanguage {
  if (raw === "zh-CN" || raw === "en-US" || raw === "system") return raw;
  return "system";
}

function applyLanguageMeta(language: AppLanguage) {
  const resolved = resolveLanguage(language);
  document.documentElement.lang = resolved === "en-US" ? "en" : "zh-CN";
  try {
    if (language === "system") {
      localStorage.removeItem("baseone-language");
    } else {
      localStorage.setItem("baseone-language", language);
    }
  } catch {
    // ignore
  }
}

const DEFAULT_SETTINGS: AppSettings = {
  language: getInitialLanguage(),
  theme: "light",
  closeBehavior: "minimize_to_tray",
  defaultEditor: "code",
  defaultBrowser: "",
  scanDepth: 3,
  logMaxLinesMemory: 2000,
  gracefulStopTimeoutMs: 4000,
  autoOpenBrowserOnStart: false,
};

function applyColorSchemeMeta(theme: "light" | "dark" | "system") {
  const meta = document.querySelector<HTMLMetaElement>('meta[name="color-scheme"]');
  const content = theme === "system" ? "light dark" : theme;
  if (meta) {
    meta.content = content;
  }
  try {
    if (theme === "system") {
      localStorage.removeItem("baseone-color-scheme");
    } else {
      localStorage.setItem("baseone-color-scheme", theme);
    }
  } catch {
    // ignore storage errors
  }
}

interface AppStoreState {
  activePage: NavPage;
  searchQuery: string;
  commandPaletteOpen: boolean;
  addProjectModalOpen: boolean;
  editingProjectId: string | null;
  buildDialogProjectId: string | null;
  settings: AppSettings;
  toasts: ToastItem[];

  setActivePage: (page: NavPage) => void;
  setSearchQuery: (q: string) => void;
  setCommandPaletteOpen: (open: boolean) => void;
  openAddProjectModal: () => void;
  openEditProjectModal: (projectId: string) => void;
  closeProjectModal: () => void;
  openBuildDialog: (projectId: string) => void;
  closeBuildDialog: () => void;
  loadSettings: () => Promise<void>;
  updateSettings: (next: AppSettings) => Promise<void>;
  setTheme: (theme: "light" | "dark" | "system") => Promise<void>;
  setLanguage: (language: AppLanguage) => Promise<void>;
  setCloseBehavior: (behavior: CloseBehavior) => Promise<void>;
  notify: (kind: ToastItem["kind"], title: string, description?: string) => void;
  dismissToast: (id: string) => void;
}

export const useAppStore = create<AppStoreState>((set, get) => ({
  activePage: "projects",
  searchQuery: "",
  commandPaletteOpen: false,
  addProjectModalOpen: false,
  editingProjectId: null,
  buildDialogProjectId: null,
  settings: DEFAULT_SETTINGS,
  toasts: [],

  setActivePage: (page) => set({ activePage: page }),
  setSearchQuery: (q) => set({ searchQuery: q }),
  setCommandPaletteOpen: (open) => set({ commandPaletteOpen: open }),
  openAddProjectModal: () => set({ addProjectModalOpen: true, editingProjectId: null }),
  openEditProjectModal: (projectId) =>
    set({ addProjectModalOpen: true, editingProjectId: projectId }),
  closeProjectModal: () => set({ addProjectModalOpen: false, editingProjectId: null }),
  openBuildDialog: (projectId) => set({ buildDialogProjectId: projectId }),
  closeBuildDialog: () => set({ buildDialogProjectId: null }),

  loadSettings: async () => {
    try {
      const settings = await api.getSettings();
      const lang = normalizeLanguage(settings.language);
      const closeBehavior: CloseBehavior =
        settings.closeBehavior === "quit" ? "quit" : "minimize_to_tray";
      const normalized = { ...settings, language: lang, closeBehavior };
      set({ settings: normalized });
      applyColorSchemeMeta(normalized.theme);
      applyLanguageMeta(normalized.language);
    } catch {
      applyColorSchemeMeta("light");
      applyLanguageMeta(get().settings.language);
    }
  },

  updateSettings: async (next) => {
    const saved = await api.saveSettings(next);
    const lang = normalizeLanguage(saved.language);
    const closeBehavior: CloseBehavior =
      saved.closeBehavior === "quit" ? "quit" : "minimize_to_tray";
    const normalized = { ...saved, language: lang, closeBehavior };
    set({ settings: normalized });
    applyColorSchemeMeta(normalized.theme);
    applyLanguageMeta(normalized.language);
  },

  setTheme: async (theme) => {
    const current = get().settings;
    applyColorSchemeMeta(theme);
    set({ settings: { ...current, theme } });
    try {
      await api.saveSettings({ ...current, theme });
    } catch {
      // keep UI responsive
    }
  },

  setLanguage: async (language) => {
    const current = get().settings;
    applyLanguageMeta(language);
    set({ settings: { ...current, language } });
    try {
      await api.saveSettings({ ...current, language });
    } catch {
      // keep UI responsive
    }
  },

  setCloseBehavior: async (closeBehavior) => {
    const current = get().settings;
    set({ settings: { ...current, closeBehavior } });
    try {
      await api.saveSettings({ ...current, closeBehavior });
    } catch {
      // keep UI responsive
    }
  },

  notify: (kind, title, description) => {
    const id = `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
    set((state) => ({
      toasts: [...state.toasts.slice(-3), { id, kind, title, description }],
    }));
    window.setTimeout(() => {
      get().dismissToast(id);
    }, 4200);
  },

  dismissToast: (id) =>
    set((state) => ({
      toasts: state.toasts.filter((t) => t.id !== id),
    })),
}));
