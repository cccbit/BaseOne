import { create } from "zustand";
import { api } from "@/services/api";
import type { Project, ProjectInput } from "@/types";
import { extractErrorMessage } from "@/utils/format";

export type ProjectViewMode = "grid" | "list";

function getInitialViewMode(): ProjectViewMode {
  try {
    const saved = localStorage.getItem("baseone-projects-view");
    if (saved === "list" || saved === "grid") return saved;
  } catch {
    // ignore
  }
  return "grid";
}

interface ProjectStoreState {
  projects: Project[];
  loading: boolean;
  error: string | null;
  selectedCategory: string;
  selectedTag: string;
  onlyFavorites: boolean;
  viewMode: ProjectViewMode;

  fetchProjects: () => Promise<void>;
  createProject: (input: ProjectInput) => Promise<Project>;
  updateProject: (projectId: string, input: ProjectInput) => Promise<Project>;
  deleteProject: (projectId: string) => Promise<void>;
  toggleFavorite: (projectId: string) => Promise<void>;
  relocateProject: (projectId: string, newPath: string) => Promise<Project>;
  setSelectedCategory: (cat: string) => void;
  setSelectedTag: (tag: string) => void;
  setOnlyFavorites: (val: boolean) => void;
  setViewMode: (mode: ProjectViewMode) => void;
}

export const useProjectStore = create<ProjectStoreState>((set, get) => ({
  projects: [],
  loading: false,
  error: null,
  selectedCategory: "ALL",
  selectedTag: "ALL",
  onlyFavorites: false,
  viewMode: getInitialViewMode(),

  fetchProjects: async () => {
    set({ loading: true, error: null });
    try {
      const projects = await api.listProjects();
      set({ projects, loading: false });
    } catch (err) {
      set({ loading: false, error: extractErrorMessage(err) });
    }
  },

  createProject: async (input) => {
    const created = await api.createProject(input);
    await get().fetchProjects();
    return created;
  },

  updateProject: async (projectId, input) => {
    const updated = await api.updateProject(projectId, input);
    await get().fetchProjects();
    return updated;
  },

  deleteProject: async (projectId) => {
    await api.deleteProject(projectId);
    set((s) => ({ projects: s.projects.filter((p) => p.id !== projectId) }));
  },

  toggleFavorite: async (projectId) => {
    const updated = await api.toggleProjectFavorite(projectId);
    set((s) => ({
      projects: s.projects.map((p) => (p.id === projectId ? updated : p)),
    }));
  },

  relocateProject: async (projectId, newPath) => {
    const updated = await api.relocateProject(projectId, newPath);
    set((s) => ({
      projects: s.projects.map((p) => (p.id === projectId ? updated : p)),
    }));
    return updated;
  },

  setSelectedCategory: (cat) => set({ selectedCategory: cat }),
  setSelectedTag: (tag) => set({ selectedTag: tag }),
  setOnlyFavorites: (val) => set({ onlyFavorites: val }),
  setViewMode: (mode) => {
    try {
      localStorage.setItem("baseone-projects-view", mode);
    } catch {
      // ignore
    }
    set({ viewMode: mode });
  },
}));
