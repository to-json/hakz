import { Component } from "solid-js";
import styles from "./Sliders.module.css";

export interface EngineParams {
  input_gain: number;
  output_gain: number;
  continuity_weight: number;
  match_threshold: number;
  min_hold_ms: number;
  crossfade_ms: number;
  min_rms: number;
}

interface SlidersProps {
  params: EngineParams;
  onParamsChange: (params: Partial<EngineParams>) => void;
}

export const Sliders: Component<SlidersProps> = (props) => {
  return (
    <div class={styles.container}>
      <div class={styles.slider}>
        <label class={styles.label}>Input</label>
        <input
          type="range"
          class={styles.range}
          min="0"
          max="2"
          step="0.01"
          value={props.params.input_gain}
          onInput={(e) =>
            props.onParamsChange({ input_gain: parseFloat(e.target.value) })
          }
        />
        <span class={styles.value}>
          {(props.params.input_gain * 100).toFixed(0)}%
        </span>
      </div>

      <div class={styles.slider}>
        <label class={styles.label}>Output</label>
        <input
          type="range"
          class={styles.range}
          min="0"
          max="2"
          step="0.01"
          value={props.params.output_gain}
          onInput={(e) =>
            props.onParamsChange({ output_gain: parseFloat(e.target.value) })
          }
        />
        <span class={styles.value}>
          {(props.params.output_gain * 100).toFixed(0)}%
        </span>
      </div>

      <div class={styles.slider}>
        <label class={styles.label}>Continuity</label>
        <input
          type="range"
          class={styles.range}
          min="0"
          max="1"
          step="0.01"
          value={props.params.continuity_weight}
          onInput={(e) =>
            props.onParamsChange({
              continuity_weight: parseFloat(e.target.value),
            })
          }
        />
        <span class={styles.value}>
          {(props.params.continuity_weight * 100).toFixed(0)}%
        </span>
      </div>

      <div class={styles.slider}>
        <label class={styles.label}>Threshold</label>
        <input
          type="range"
          class={styles.range}
          min="0"
          max="0.5"
          step="0.01"
          value={props.params.match_threshold}
          onInput={(e) =>
            props.onParamsChange({
              match_threshold: parseFloat(e.target.value),
            })
          }
        />
        <span class={styles.value}>
          {(props.params.match_threshold * 100).toFixed(0)}%
        </span>
      </div>

      <div class={styles.slider}>
        <label class={styles.label}>Hold</label>
        <input
          type="range"
          class={styles.range}
          min="0"
          max="500"
          step="10"
          value={props.params.min_hold_ms}
          onInput={(e) =>
            props.onParamsChange({
              min_hold_ms: parseFloat(e.target.value),
            })
          }
        />
        <span class={styles.value}>{props.params.min_hold_ms.toFixed(0)}ms</span>
      </div>

      <div class={styles.slider}>
        <label class={styles.label}>Crossfade</label>
        <input
          type="range"
          class={styles.range}
          min="5"
          max="200"
          step="5"
          value={props.params.crossfade_ms}
          onInput={(e) =>
            props.onParamsChange({
              crossfade_ms: parseFloat(e.target.value),
            })
          }
        />
        <span class={styles.value}>{props.params.crossfade_ms.toFixed(0)}ms</span>
      </div>

      <div class={styles.slider}>
        <label class={styles.label}>Gate</label>
        <input
          type="range"
          class={styles.range}
          min="0"
          max="0.2"
          step="0.001"
          value={props.params.min_rms}
          onInput={(e) =>
            props.onParamsChange({
              min_rms: parseFloat(e.target.value),
            })
          }
        />
        <span class={styles.value}>
          {props.params.min_rms < 0.001
            ? "Off"
            : (props.params.min_rms * 100).toFixed(1) + "%"}
        </span>
      </div>
    </div>
  );
};
