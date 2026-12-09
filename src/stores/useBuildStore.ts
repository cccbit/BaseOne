import { create } from "zustand";
import { api } from "@/services/api";
import type { BuildRecord, RuntimeLogLine, StartBuildRequest } from "@/types";

const MAX_BUILD_LOG_LINES = 2500;

interface BuildStoreState {
  builds: BuildRecord[];
  activeBuildId: string | null;
  logsByBuild: Record<string, RuntimeLogLine[]>;
  loading: boolean;

  fetchBuilds: (projectId?: string) => Promise<void>;
  selectBuild: (buildId: string) => Promise<void>;
  startBuild: (req: StartBuildRequest) => Promise<BuildRecord>;
  cancelBuild: (buildId: string) => Promise<void>;
  appendBuildLogEvent: (buildId: string, entry: RuntimeLogLine) => void;
  upsertBuildFromEvent: (record: BuildRecord) => void;
}

export const useBuildStore = create<BuildStoreState>((set, get) => ({
  builds: [],
  activeBuildId: null,
  logsByBuild: {},
  loading: false,

  fetchBuilds: async (projectId) => {
    set({ loading: true });
    try {
      const builds = await api.listBuildHistory(projectId, 60);
      set((state) => {
        const preferred =
          state.activeBuildId && builds.some((b) => b.id === state.activeBuildId)
            ? state.activeBuildId
            : builds[0]?.id ?? null;
        return { builds, activeBuildId: preferred, loading: false };
      });
      const current = get().activeBuildId;
      if (current && !get().logsByBuild[current]) {
        const logs = await api.getBuildLogs(current, 1000);
        set((s) => ({ logsByBuild: { ...s.logsByBuild, [current]: logs } }));
      }
    } catch {
      set({ loading: false });
    }
  },

  selectBuild: async (buildId) => {
    set({ activeBuildId: buildId });
    try {
      const logs = await api.getBuildLogs(buildId, 1000);
      set((s) => ({ logsByBuild: { ...s.logsByBuild, [buildId]: logs } }));
    } catch {
      // ignore
    }
  },

  startBuild: async (req) => {
    const record = await api.startProjectBuild(req);
    set((s) => ({
      builds: [record, ...s.builds.filter((b) => b.id !== record.id)],
      activeBuildId: record.id,
      logsByBuild: { ...s.logsByBuild, [record.id]: [] },
    }));
    return record;
  },

  cancelBuild: async (buildId) => {
    await api.cancelProjectBuild(buildId);
  },

  appendBuildLogEvent: (buildId, entry) => {
    set((state) => {
      const existing = state.logsByBuild[buildId] ?? [];
      if (existing.length > 0 && existing[existing.length - 1].seq === entry.seq) {
        return state;
      }
      const next =
        existing.length >= MAX_BUILD_LOG_LINES
          ? [...existing.slice(existing.length - MAX_BUILD_LOG_LINES + 1), entry]
          : [...existing, entry];
      return {
        logsByBuild: {
          ...state.logsByBuild,
          [buildId]: next,
        },
      };
    });
  },

  upsertBuildFromEvent: (record) => {
    set((state) => {
      const exists = state.builds.some((b) => b.id === record.id);
      const builds = exists
        ? state.builds.map((b) => (b.id === record.id ? record : b))
        : [record, ...state.builds];
      return { builds };
    });
  },
}));
