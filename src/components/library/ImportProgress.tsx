import { Component } from "solid-js";
import styles from "./ImportProgress.module.css";

interface ImportProgressProps {
  progress: number;
}

const stages = [
  { min: 0, max: 10, label: "Opening video..." },
  { min: 10, max: 30, label: "Extracting audio..." },
  { min: 30, max: 50, label: "Detecting onsets..." },
  { min: 50, max: 90, label: "Analyzing grains..." },
  { min: 90, max: 100, label: "Building index..." },
];

export const ImportProgress: Component<ImportProgressProps> = (props) => {
  const currentStage = () => {
    const p = props.progress;
    return stages.find((s) => p >= s.min && p < s.max) || stages[stages.length - 1];
  };

  return (
    <div class={styles.container}>
      <div class={styles.content}>
        <div class={styles.spinner} />
        <h2 class={styles.title}>Analyzing Video</h2>
        <p class={styles.stage}>{currentStage().label}</p>
        <div class={styles.progressBar}>
          <div
            class={styles.progressFill}
            style={{ width: `${props.progress}%` }}
          />
        </div>
        <p class={styles.percent}>{props.progress}%</p>
      </div>
    </div>
  );
};
