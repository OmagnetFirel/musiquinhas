import { invoke, isTauri } from "@tauri-apps/api/core";

/** Mirrors `AppInfo` in src-tauri/src/commands.rs. */
export interface AppInfo {
  version: string;
  schemaVersion: number;
  scoreCount: number;
  dataDir: string;
}

export async function getAppInfo(): Promise<AppInfo | null> {
  if (!isTauri()) return null; // plain `vite` in a browser: no backend
  return invoke<AppInfo>("app_info");
}
