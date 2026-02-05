import { Component, Show, createSignal } from "solid-js";
import { DropZone } from "./DropZone";
import { ImportProgress } from "./ImportProgress";
import { ScatterPlot } from "./ScatterPlot";
import { TimelineStrip } from "./TimelineStrip";
import { GrainTable } from "./GrainTable";
import { AnalysisConfig } from "./AnalysisConfig";
import { useCorpusStore } from "../../stores/corpus";
import styles from "./LibraryTab.module.css";

type ViewMode = "scatter" | "timeline" | "table";

export const LibraryTab: Component = () => {
  const corpus = useCorpusStore();
  const [viewMode, setViewMode] = createSignal<ViewMode>("scatter");
  const [configOpen, setConfigOpen] = createSignal(false);

  return (
    <div class={styles.container}>
      <Show when={!corpus.isLoaded() && !corpus.isAnalyzing()}>
        <DropZone onDrop={corpus.analyzeVideo} />
      </Show>

      <Show when={corpus.isAnalyzing()}>
        <ImportProgress progress={corpus.progress()} />
      </Show>

      <Show when={corpus.isLoaded()}>
        <div class={styles.toolbar}>
          <div class={styles.viewButtons}>
            <button
              class={styles.viewButton}
              classList={{ [styles.active]: viewMode() === "scatter" }}
              onClick={() => setViewMode("scatter")}
              title="Scatter View"
            >
              <ScatterIcon />
            </button>
            <button
              class={styles.viewButton}
              classList={{ [styles.active]: viewMode() === "timeline" }}
              onClick={() => setViewMode("timeline")}
              title="Timeline View"
            >
              <TimelineIcon />
            </button>
            <button
              class={styles.viewButton}
              classList={{ [styles.active]: viewMode() === "table" }}
              onClick={() => setViewMode("table")}
              title="Table View"
            >
              <TableIcon />
            </button>
          </div>

          <div class={styles.info}>
            <span class={styles.grainCount}>{corpus.grainCount()} grains</span>
            <span class={styles.duration}>{formatDuration(corpus.duration())}</span>
          </div>

          <button
            class={styles.configButton}
            onClick={() => setConfigOpen((prev) => !prev)}
          >
            Settings
          </button>
        </div>

        <div class={styles.content}>
          <Show when={viewMode() === "scatter"}>
            <ScatterPlot
              grains={corpus.grains()}
              projection={corpus.projection()}
              selectedId={corpus.selectedGrainId()}
              onSelect={corpus.selectGrain}
            />
          </Show>

          <Show when={viewMode() === "timeline"}>
            <TimelineStrip
              grains={corpus.grains()}
              duration={corpus.duration()}
              selectedId={corpus.selectedGrainId()}
              onSelect={corpus.selectGrain}
            />
          </Show>

          <Show when={viewMode() === "table"}>
            <GrainTable
              grains={corpus.grains()}
              selectedId={corpus.selectedGrainId()}
              onSelect={corpus.selectGrain}
            />
          </Show>
        </div>

        <Show when={configOpen()}>
          <AnalysisConfig
            config={corpus.analysisConfig()}
            onConfigChange={corpus.setAnalysisConfig}
            onClose={() => setConfigOpen(false)}
          />
        </Show>
      </Show>
    </div>
  );
};

function formatDuration(ms: number): string {
  const seconds = Math.floor(ms / 1000);
  const minutes = Math.floor(seconds / 60);
  const secs = seconds % 60;
  return `${minutes}:${secs.toString().padStart(2, "0")}`;
}

const ScatterIcon: Component = () => (
  <svg width="14" height="14" viewBox="0 0 14 14" fill="currentColor">
    <circle cx="3" cy="5" r="1.5" />
    <circle cx="7" cy="3" r="1.5" />
    <circle cx="11" cy="6" r="1.5" />
    <circle cx="5" cy="9" r="1.5" />
    <circle cx="9" cy="11" r="1.5" />
  </svg>
);

const TimelineIcon: Component = () => (
  <svg width="14" height="14" viewBox="0 0 14 14" fill="currentColor">
    <rect x="1" y="5" width="3" height="4" rx="0.5" />
    <rect x="5" y="4" width="2" height="6" rx="0.5" />
    <rect x="8" y="6" width="2" height="2" rx="0.5" />
    <rect x="11" y="3" width="2" height="8" rx="0.5" />
  </svg>
);

const TableIcon: Component = () => (
  <svg width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.2">
    <rect x="1" y="1" width="12" height="12" rx="1" />
    <line x1="1" y1="5" x2="13" y2="5" />
    <line x1="1" y1="9" x2="13" y2="9" />
    <line x1="5" y1="1" x2="5" y2="13" />
  </svg>
);
