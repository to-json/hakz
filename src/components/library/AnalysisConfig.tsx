import { Component, createEffect, createSignal } from "solid-js";
import styles from "./AnalysisConfig.module.css";

export interface AnalysisConfigData {
  fft_size: number;
  hop_size: number;
  onset_threshold: number;
  min_grain_ms: number;
  max_grain_ms: number;
}

interface AnalysisConfigProps {
  config: AnalysisConfigData;
  onConfigChange: (config: AnalysisConfigData) => void;
  onClose?: () => void;
  inline?: boolean;
}

const presets = {
  rhythmic: {
    name: "Rhythmic",
    fft_size: 1024,
    hop_size: 256,
    onset_threshold: 0.3,
    min_grain_ms: 50,
    max_grain_ms: 500,
  },
  textural: {
    name: "Textural",
    fft_size: 4096,
    hop_size: 1024,
    onset_threshold: 0.1,
    min_grain_ms: 100,
    max_grain_ms: 2000,
  },
  speech: {
    name: "Speech",
    fft_size: 2048,
    hop_size: 512,
    onset_threshold: 0.2,
    min_grain_ms: 80,
    max_grain_ms: 800,
  },
};

export const AnalysisConfig: Component<AnalysisConfigProps> = (props) => {
  const [config, setConfig] = createSignal({ ...props.config });

  // Sync internal state when parent updates config (e.g. note division buttons)
  createEffect(() => {
    setConfig({ ...props.config });
  });

  const applyPreset = (preset: keyof typeof presets) => {
    const p = presets[preset];
    setConfig({
      fft_size: p.fft_size,
      hop_size: p.hop_size,
      onset_threshold: p.onset_threshold,
      min_grain_ms: p.min_grain_ms,
      max_grain_ms: p.max_grain_ms,
    });
  };

  const handleApply = () => {
    props.onConfigChange(config());
    props.onClose?.();
  };

  // Auto-apply changes when inline (no Apply button needed)
  const handleInlineChange = (updater: (c: AnalysisConfigData) => AnalysisConfigData) => {
    const updated = updater(config());
    setConfig(updated);
    props.onConfigChange(updated);
  };

  const onChangeField = props.inline ? handleInlineChange : setConfig;

  const configContent = (
    <>
      <div class={styles.section}>
        <label class={styles.label}>Presets</label>
        <div class={styles.presets}>
          <button
            class={styles.presetButton}
            onClick={() => applyPreset("rhythmic")}
          >
            Rhythmic
          </button>
          <button
            class={styles.presetButton}
            onClick={() => applyPreset("textural")}
          >
            Textural
          </button>
          <button
            class={styles.presetButton}
            onClick={() => applyPreset("speech")}
          >
            Speech
          </button>
        </div>
      </div>

      <div class={styles.section}>
        <label class={styles.label}>FFT Size</label>
        <select
          class={styles.select}
          value={config().fft_size}
          onChange={(e) =>
            onChangeField((c) => ({ ...c, fft_size: parseInt(e.target.value) }))
          }
        >
          <option value="512">512</option>
          <option value="1024">1024</option>
          <option value="2048">2048</option>
          <option value="4096">4096</option>
        </select>
      </div>

      <div class={styles.section}>
        <label class={styles.label}>Hop Size</label>
        <select
          class={styles.select}
          value={config().hop_size}
          onChange={(e) =>
            onChangeField((c) => ({ ...c, hop_size: parseInt(e.target.value) }))
          }
        >
          <option value="128">128</option>
          <option value="256">256</option>
          <option value="512">512</option>
          <option value="1024">1024</option>
        </select>
      </div>

      <div class={styles.section}>
        <label class={styles.label}>
          Onset Threshold: {config().onset_threshold.toFixed(2)}
        </label>
        <input
          type="range"
          class={styles.slider}
          min="0.05"
          max="0.5"
          step="0.01"
          value={config().onset_threshold}
          onInput={(e) =>
            onChangeField((c) => ({
              ...c,
              onset_threshold: parseFloat(e.target.value),
            }))
          }
        />
      </div>

      <div class={styles.section}>
        <label class={styles.label}>
          Min Grain Duration: {config().min_grain_ms}ms
        </label>
        <input
          type="range"
          class={styles.slider}
          min="1"
          max="500"
          step="1"
          value={config().min_grain_ms}
          onInput={(e) =>
            onChangeField((c) => ({
              ...c,
              min_grain_ms: parseInt(e.target.value),
            }))
          }
        />
      </div>

      <div class={styles.section}>
        <label class={styles.label}>
          Max Grain Duration: {config().max_grain_ms}ms
        </label>
        <input
          type="range"
          class={styles.slider}
          min="1"
          max="5000"
          step="1"
          value={config().max_grain_ms}
          onInput={(e) =>
            onChangeField((c) => ({
              ...c,
              max_grain_ms: parseInt(e.target.value),
            }))
          }
        />
      </div>
    </>
  );

  if (props.inline) {
    return <div class={styles.inlinePanel}>{configContent}</div>;
  }

  return (
    <div class={styles.overlay} onClick={props.onClose}>
      <div class={styles.panel} onClick={(e) => e.stopPropagation()}>
        <div class={styles.header}>
          <h3 class={styles.title}>Analysis Settings</h3>
          <button class={styles.closeButton} onClick={props.onClose}>
            ×
          </button>
        </div>

        <div class={styles.content}>
          {configContent}
        </div>

        <div class={styles.footer}>
          <button class={styles.cancelButton} onClick={props.onClose}>
            Cancel
          </button>
          <button class={styles.applyButton} onClick={handleApply}>
            Apply
          </button>
        </div>
      </div>
    </div>
  );
};
