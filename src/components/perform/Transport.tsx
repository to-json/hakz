import { Component } from "solid-js";
import styles from "./Transport.module.css";

interface TransportProps {
  isRunning: boolean;
  onStart: () => void;
  onStop: () => void;
}

export const Transport: Component<TransportProps> = (props) => {
  const handleClick = () => {
    if (props.isRunning) {
      props.onStop();
    } else {
      props.onStart();
    }
  };

  return (
    <button
      class={styles.button}
      classList={{ [styles.running]: props.isRunning }}
      onClick={handleClick}
      title={props.isRunning ? "Stop (Space)" : "Start (Space)"}
    >
      {props.isRunning ? <StopIcon /> : <PlayIcon />}
      <span class={styles.label}>{props.isRunning ? "Stop" : "Start"}</span>
    </button>
  );
};

const PlayIcon: Component = () => (
  <svg
    width="16"
    height="16"
    viewBox="0 0 16 16"
    fill="currentColor"
  >
    <path d="M4 2.5v11l9-5.5L4 2.5z" />
  </svg>
);

const StopIcon: Component = () => (
  <svg
    width="16"
    height="16"
    viewBox="0 0 16 16"
    fill="currentColor"
  >
    <rect x="3" y="3" width="10" height="10" rx="1" />
  </svg>
);
