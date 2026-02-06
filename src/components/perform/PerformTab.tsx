import { Component, Show, createSignal } from "solid-js";
import { VideoPanel } from "./VideoPanel";
import { Waveform } from "./Waveform";
import { CorpusIndicator } from "./CorpusIndicator";
import { Sliders } from "./Sliders";
import { Transport } from "./Transport";
import { useEngineStore } from "../../stores/engine";
import { useCorpusStore } from "../../stores/corpus";
import styles from "./PerformTab.module.css";

type ViewMode = "full" | "minimal" | "video";

export const PerformTab: Component = () => {
  const engine = useEngineStore();
  const corpus = useCorpusStore();
  const [viewMode, setViewMode] = createSignal<ViewMode>("full");

  const cycleViewMode = () => {
    setViewMode((mode) => {
      switch (mode) {
        case "full":
          return "minimal";
        case "minimal":
          return "video";
        case "video":
          return "full";
      }
    });
  };

  return (
    <div class={styles.container}>
      <Show
        when={corpus.isLoaded()}
        fallback={
          <div class={styles.placeholder}>
            <p>Import a video in the Library tab to begin</p>
          </div>
        }
      >
        <div class={styles.main}>
          <div class={styles.videoSection}>
            <VideoPanel
              frameUrl={engine.currentFrameUrl()}
              grainId={engine.currentGrainId()}
              onPopOut={engine.popOutVideo}
            />
          </div>

          <Show when={viewMode() !== "video"}>
            <div class={styles.visualsSection}>
              <Show when={viewMode() === "full"}>
                <div class={styles.waveformRow}>
                  <Waveform samples={engine.inputWaveform()} label="Input" />
                </div>
                <div class={styles.indicatorRow}>
                  <CorpusIndicator
                    grains={corpus.grains()}
                    projection={corpus.projection()}
                    currentId={engine.currentGrainId()}
                    matchConfidence={engine.matchConfidence()}
                  />
                </div>
              </Show>

              <Show when={viewMode() === "minimal"}>
                <div class={styles.minimalRow}>
                  <div class={styles.confidenceMeter}>
                    <span class={styles.meterLabel}>Match</span>
                    <div class={styles.meterBar}>
                      <div
                        class={styles.meterFill}
                        style={{ width: `${engine.matchConfidence() * 100}%` }}
                      />
                    </div>
                    <span class={styles.meterValue}>
                      {(engine.matchConfidence() * 100).toFixed(0)}%
                    </span>
                  </div>
                </div>
              </Show>
            </div>
          </Show>
        </div>

        <div class={styles.controls}>
          <div class={styles.controlsLeft}>
            <Transport
              isRunning={engine.isRunning()}
              onStart={engine.start}
              onStop={engine.stop}
            />
            <button
              class={styles.viewButton}
              onClick={cycleViewMode}
              title="Cycle view mode (1/2/3)"
            >
              {viewMode() === "full"
                ? "Full"
                : viewMode() === "minimal"
                  ? "Minimal"
                  : "Video Only"}
            </button>
            <Show
              when={engine.audioFileName()}
              fallback={
                <button
                  class={styles.viewButton}
                  onClick={engine.loadAudioFile}
                  disabled={engine.isRunning()}
                  title="Load audio file as input"
                >
                  File Input
                </button>
              }
            >
              <div class={styles.audioFileLoaded}>
                <span class={styles.audioFileName} title={engine.audioFileName()!}>
                  {engine.audioFileName()!.length > 18
                    ? engine.audioFileName()!.slice(0, 15) + "..."
                    : engine.audioFileName()!}
                </span>
                <button
                  class={styles.clearFileButton}
                  onClick={engine.clearAudioFile}
                  disabled={engine.isRunning()}
                  title="Clear audio file"
                >
                  &times;
                </button>
              </div>
            </Show>
          </div>

          <div class={styles.controlsCenter}>
            <Sliders
              params={engine.params()}
              onParamsChange={engine.setParams}
            />
          </div>

          <div class={styles.controlsRight}>
            <div class={styles.grainInfo}>
              <span class={styles.grainLabel}>Grain</span>
              <span class={styles.grainId}>
                {engine.currentGrainId() ?? "—"}
              </span>
            </div>
          </div>
        </div>
      </Show>
    </div>
  );
};
