import { useEffect } from "react";
import { resolveLanguage } from "@/i18n";
import { useAppStore } from "@/stores/useAppStore";
import { useProjectStore } from "@/stores/useProjectStore";
import { useRuntimeStore } from "@/stores/useRuntimeStore";
import { useEnvStore } from "@/stores/useEnvStore";
import { useTauriEvents } from "@/hooks/useTauriEvents";
import { AppLayout } from "@/layouts/AppLayout";
import { ProjectsPage } from "@/pages/projects/ProjectsPage";
import { RuntimePage } from "@/pages/runtime/RuntimePage";
import { EnvironmentsPage } from "@/pages/environments/EnvironmentsPage";
import { SettingsPage } from "@/pages/settings/SettingsPage";
import { ProjectFormDialog } from "@/components/ProjectFormDialog";
import { BuildRunnerDialog } from "@/components/BuildRunnerDialog";
import { CommandPalette } from "@/components/CommandPalette";
import { ToastContainer } from "@/components/ui/primitives";

export function App() {
  const activePage = useAppStore((s) => s.activePage);
  const sessions = useRuntimeStore((s) => s.sessions);

  useTauriEvents();

  useEffect(() => {
    useAppStore.getState().loadSettings();
    useProjectStore.getState().fetchProjects();
    useRuntimeStore.getState().fetchSessions();
    useEnvStore.getState().fetchEnvironments();

    const onLanguageChange = () => {
      const langSetting = useAppStore.getState().settings.language;
      if (langSetting === "system") {
        const resolved = resolveLanguage("system");
        document.documentElement.lang = resolved === "en-US" ? "en" : "zh-CN";
      }
    };
    window.addEventListener("languagechange", onLanguageChange);
    return () => window.removeEventListener("languagechange", onLanguageChange);
  }, []);

  const hasRunning = sessions.some(
    (s) => s.status === "running" || s.status === "starting"
  );

  // 仅当有运行中的本地项目时，低频采集进程树 CPU & 内存指标（每 2.5 秒）；空闲状态零定时开销
  useEffect(() => {
    if (!hasRunning) return;
    useRuntimeStore.getState().fetchMetrics();
    const timer = window.setInterval(() => {
      useRuntimeStore.getState().fetchMetrics();
    }, 2500);
    return () => window.clearInterval(timer);
  }, [hasRunning]);

  return (
    <>
      <AppLayout>
        {activePage === "projects" && <ProjectsPage />}
        {activePage === "runtime" && <RuntimePage />}
        {activePage === "environments" && <EnvironmentsPage />}
        {activePage === "settings" && <SettingsPage />}
      </AppLayout>

      <ProjectFormDialog />
      <BuildRunnerDialog />
      <CommandPalette />
      <ToastContainer />
    </>
  );
}

export default App;
