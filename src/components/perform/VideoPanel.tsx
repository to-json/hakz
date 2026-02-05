import { Component, Show } from "solid-js";
import styles from "./VideoPanel.module.css";

interface VideoPanelProps {
  frameUrl: string | null;
  grainId: number | null;
  onPopOut: () => void;
}

export const VideoPanel: Component<VideoPanelProps> = (props) => {
  return (
    <div class={styles.container}>
      <Show
        when={props.frameUrl}
        fallback={
          <div class={styles.placeholder}>
            <span>No video frame</span>
          </div>
        }
      >
        <img
          src={props.frameUrl!}
          alt=""
          class={styles.frame}
        />
      </Show>

      <div class={styles.overlay}>
        <button
          class={styles.popOutButton}
          onClick={props.onPopOut}
          title="Pop out video (F)"
        >
          <PopOutIcon />
        </button>
      </div>
    </div>
  );
};

const PopOutIcon: Component = () => (
  <svg
    width="16"
    height="16"
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    stroke-width="1.5"
  >
    <path d="M9 2h5v5M14 2L8 8M6 3H3v10h10v-3" />
  </svg>
);
