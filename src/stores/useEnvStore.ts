import { create } from "zustand";
import { api } from "@/services/api";
import type { EnvironmentInfo, ProjectEnvCompatibility } from "@/types";
import { extractErrorMessage } from "@/utils/format";
import { resolveLanguage } from "@/i18n";
import { useAppStore } from "./useAppStore";

interface EnvStoreState {
  environments: EnvironmentInfo[];
  compatibility: ProjectEnvCompatibility[];
  loading: boolean;
  refreshing: boolean;
  error: string | null;

  fetchEnvironments: () => Promise<void>;
  refreshEnvironments: () => Promise<void>;
  fetchCompatibility: () => Promise<void>;
}

export const useEnvStore = create<EnvStoreState>((set) => ({
  environments: [],
  compatibility: [],
  loading: false,
  refreshing: false,
  error: null,

  fetchEnvironments: async () => {
    set({ loading: true, error: null });
    try {
      const [environments, compatibility] = await Promise.all([
        api.getEnvironments(),
        api.checkAllProjectsCompatibility(),
      ]);
      set({ environments, compatibility, loading: false });
    } catch (err) {
      set({ loading: false, error: extractErrorMessage(err) });
    }
  },

  refreshEnvironments: async () => {
    set({ refreshing: true, error: null });
    try {
      const environments = await api.refreshAllEnvironments();
      const compatibility = await api.checkAllProjectsCompatibility();
      set({ environments, compatibility, refreshing: false });
      const lang = resolveLanguage(useAppStore.getState().settings.language);
      useAppStore
        .getState()
        .notify(
          "success",
          lang === "en-US" ? "Environment check complete" : "环境检测完成",
          lang === "en-US"
            ? "Refreshed all local runtimes and project compatibility."
            : "已刷新全部本地开发环境与版本兼容性。"
        );
    } catch (err) {
      const msg = extractErrorMessage(err);
      set({ refreshing: false, error: msg });
      useAppStore.getState().notify("error", "环境检测失败", msg);
    }
  },

  fetchCompatibility: async () => {
    try {
      const compatibility = await api.checkAllProjectsCompatibility();
      set({ compatibility });
    } catch {
      // ignore
    }
  },
}));
