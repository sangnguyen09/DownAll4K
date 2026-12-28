import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import type { AppRuntimeInfo, AppUpdateInfo, AppUpdateProgress } from "../types";

export type AppUpdateError = "jobs-active" | "generic" | null;

export function useAppUpdate() {
  const [runtime, setRuntime] = useState<AppRuntimeInfo | null>(null);
  const [update, setUpdate] = useState<AppUpdateInfo | null>(null);
  const [progress, setProgress] = useState<AppUpdateProgress | null>(null);
  const [installing, setInstalling] = useState(false);
  const [error, setError] = useState<AppUpdateError>(null);

  useEffect(() => {
    let active = true;
    api.runtimeInfo().then((value) => { if (active) setRuntime(value); }).catch(() => undefined);
    return () => { active = false; };
  }, []);

  useEffect(() => {
    let active = true;
    // Being offline or having no release yet is not worth interrupting the user for.
    api.checkAppUpdate().then((value) => { if (active) setUpdate(value); }).catch(() => undefined);
    return () => { active = false; };
  }, []);

  useEffect(() => {
    let active = true;
    const unlisten = listen<AppUpdateProgress>("app-update://progress", (event) => {
      if (!active) return;
      setInstalling(true);
      setProgress(event.payload);
    });
    return () => {
      active = false;
      unlisten.then((dispose) => dispose());
    };
  }, []);

  const install = useCallback(async () => {
    setInstalling(true);
    setError(null);
    setProgress({ phase: "downloading", downloadedBytes: 0, totalBytes: null, percent: 0 });
    try {
      await api.installAppUpdate();
    } catch (reason) {
      setError(String(reason).includes("APP_UPDATE_JOBS_ACTIVE") ? "jobs-active" : "generic");
      setInstalling(false);
      setProgress(null);
    }
  }, []);

  return { runtime, update, progress, installing, error, install };
}
