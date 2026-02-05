import { Component, createSignal } from "solid-js";
import { open } from "@tauri-apps/plugin-dialog";
import styles from "./DropZone.module.css";

interface DropZoneProps {
  onDrop: (path: string) => void;
}

export const DropZone: Component<DropZoneProps> = (props) => {
  const [isDragging, setIsDragging] = createSignal(false);

  const handleDragOver = (e: DragEvent) => {
    e.preventDefault();
    setIsDragging(true);
  };

  const handleDragLeave = (e: DragEvent) => {
    e.preventDefault();
    setIsDragging(false);
  };

  const handleDrop = (e: DragEvent) => {
    e.preventDefault();
    setIsDragging(false);

    const files = e.dataTransfer?.files;
    if (files && files.length > 0) {
      const file = files[0];
      // For Tauri, we need the file path
      // The file object from drop doesn't have the path in web context
      // So we use the name and let Tauri handle it
      if (file.name.match(/\.(mp4|mov|avi|mkv|webm)$/i)) {
        // In Tauri context, we'd get the path differently
        // For now, prompt user to use file picker
        handleBrowse();
      }
    }
  };

  const handleBrowse = async () => {
    const result = await open({
      multiple: false,
      filters: [
        {
          name: "Video",
          extensions: ["mp4", "mov", "avi", "mkv", "webm"],
        },
      ],
    });

    if (result && typeof result === "string") {
      props.onDrop(result);
    }
  };

  return (
    <div
      class={styles.container}
      classList={{ [styles.dragging]: isDragging() }}
      onDragOver={handleDragOver}
      onDragLeave={handleDragLeave}
      onDrop={handleDrop}
    >
      <div class={styles.content}>
        <div class={styles.icon}>
          <VideoIcon />
        </div>
        <h2 class={styles.title}>Import Video</h2>
        <p class={styles.subtitle}>
          Drag & drop a video file here, or{" "}
          <button class={styles.browseButton} onClick={handleBrowse}>
            browse
          </button>
        </p>
        <p class={styles.hint}>Supported formats: MP4, MOV, AVI, MKV, WebM</p>
      </div>
    </div>
  );
};

const VideoIcon: Component = () => (
  <svg
    width="48"
    height="48"
    viewBox="0 0 48 48"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
  >
    <rect x="4" y="8" width="32" height="32" rx="2" />
    <path d="M36 18l8-6v24l-8-6V18z" />
    <circle cx="16" cy="24" r="6" />
  </svg>
);
