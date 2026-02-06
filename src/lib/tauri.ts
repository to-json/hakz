import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";

export async function openVideoFile(): Promise<string | null> {
  const result = await open({
    multiple: false,
    filters: [
      {
        name: "Video",
        extensions: ["mp4", "mov", "avi", "mkv", "webm"],
      },
    ],
  });

  return typeof result === "string" ? result : null;
}

export async function openAudioFile(): Promise<string | null> {
  const result = await open({
    multiple: false,
    filters: [
      {
        name: "Audio",
        extensions: ["wav", "mp3", "flac", "ogg", "aiff", "aif", "m4a"],
      },
    ],
  });

  return typeof result === "string" ? result : null;
}

export async function openProjectFile(): Promise<string | null> {
  const result = await open({
    multiple: false,
    filters: [
      {
        name: "HaKZ Project",
        extensions: ["hakz"],
      },
    ],
  });

  return typeof result === "string" ? result : null;
}

export async function saveProjectFile(): Promise<string | null> {
  const result = await save({
    filters: [
      {
        name: "HaKZ Project",
        extensions: ["hakz"],
      },
    ],
  });

  return result;
}

export { invoke };
