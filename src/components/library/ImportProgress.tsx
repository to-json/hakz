import { Component } from "solid-js";
import styles from "./ImportProgress.module.css";

interface ImportProgressProps {
  progress: number;
  phase?: "prepare" | "analyze";
}

const prepareStages = [
  { min: 0, max: 50, label: "Transcoding video..." },
  { min: 50, max: 80, label: "Extracting audio..." },
  { min: 80, max: 100, label: "Detecting tempo..." },
];

const analyzeStages = [
  { min: 0, max: 30, label: "Detecting onsets..." },
  { min: 30, max: 50, label: "Segmenting grains..." },
  { min: 50, max: 90, label: "Analyzing grains..." },
  { min: 90, max: 100, label: "Building index..." },
];

export const ImportProgress: Component<ImportProgressProps> = (props) => {
  const stages = () => props.phase === "prepare" ? prepareStages : analyzeStages;
  const title = () => props.phase === "prepare" ? "Preparing Video" : "Analyzing Grains";

  const currentStage = () => {
    const p = props.progress;
    const s = stages();
    return s.find((st) => p >= st.min && p < st.max) || s[s.length - 1];
  };

  return (
    <div class={styles.container}>
      <div class={styles.content}>
        <div class={styles.spinner} />
        <h2 class={styles.title}>{title()}</h2>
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
