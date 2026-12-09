import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import type {
  BuildLogEvent,
  BuildStatusEvent,
  RuntimeLogEvent,
  RuntimeStatusEvent,
} from "@/types";
import { useRuntimeStore } from "@/stores/useRuntimeStore";
import { useBuildStore } from "@/stores/useBuildStore";
import { useProjectStore } from "@/stores/useProjectStore";

export function useTauriEvents() {
  useEffect(() => {
    const unlisteners: Array<() => void> = [];
    let cancelled = false;

    async function setup() {
      const un1 = await listen<RuntimeLogEvent>("runtime:log", (event) => {
        useRuntimeStore
          .getState()
          .appendLogEvent(event.payload.sessionId, event.payload.entry);
      });
      if (cancelled) {
        un1();
        return;
      }
      unlisteners.push(un1);

      const un2 = await listen<RuntimeStatusEvent>("runtime:status", (event) => {
        useRuntimeStore.getState().upsertSessionFromEvent(event.payload.session);
      });
      if (cancelled) {
        un2();
        return;
      }
      unlisteners.push(un2);

      const un3 = await listen<BuildLogEvent>("build:log", (event) => {
        useBuildStore.getState().appendBuildLogEvent(event.payload.buildId, {
          seq: event.payload.seq,
          timestamp: event.payload.timestamp,
          stream: event.payload.stream,
          line: event.payload.line,
        });
      });
      if (cancelled) {
        un3();
        return;
      }
      unlisteners.push(un3);

      const un4 = await listen<BuildStatusEvent>("build:status", (event) => {
        useBuildStore.getState().upsertBuildFromEvent(event.payload.record);
      });
      if (cancelled) {
        un4();
        return;
      }
      unlisteners.push(un4);

      const un5 = await listen<string>("project:updated", () => {
        useProjectStore.getState().fetchProjects();
      });
      if (cancelled) {
        un5();
        return;
      }
      unlisteners.push(un5);
    }

    setup().catch(() => {
      // 在非 Tauri 浏览器预览模式下安全忽略
    });

    return () => {
      cancelled = true;
      for (const un of unlisteners) {
        un();
      }
    };
  }, []);
}
