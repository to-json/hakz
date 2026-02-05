import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";

export interface ProjectState {
  videoPath: string;
  grainCount: number;
  duration: number;
}

export async function saveProject(): Promise<boolean> {
  const path = await save({
    filters: [{ name: "HaKZ Project", extensions: ["hakz"] }],
    defaultPath: "untitled.hakz",
  });

  if (!path) return false;

  try {
    await invoke("save_project", { path });
    return true;
  } catch (error) {
    console.error("Failed to save project:", error);
    return false;
  }
}

export async function loadProject(): Promise<boolean> {
  const path = await open({
    filters: [{ name: "HaKZ Project", extensions: ["hakz"] }],
    multiple: false,
  });

  if (!path || typeof path !== "string") return false;

  try {
    await invoke("load_project", { path });
    return true;
  } catch (error) {
    console.error("Failed to load project:", error);
    return false;
  }
}
