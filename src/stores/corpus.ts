import { createSignal } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { AnalysisConfigData } from "../components/library/AnalysisConfig";

export interface GrainInfo {
  id: number;
  timestamp_ms: number;
  duration_ms: number;
  rms: number;
  centroid: number;
  thumbnail: string | null;
}

interface AnalysisResult {
  grain_count: number;
  duration_ms: number;
  video_width: number;
  video_height: number;
  grains: GrainInfo[];
  projection: [number, number][];
}

const [grains, setGrains] = createSignal<GrainInfo[]>([]);
const [projection, setProjection] = createSignal<[number, number][]>([]);
const [duration, setDuration] = createSignal(0);
const [isLoaded, setIsLoaded] = createSignal(false);
const [isAnalyzing, setIsAnalyzing] = createSignal(false);
const [progress, setProgress] = createSignal(0);
const [selectedGrainId, setSelectedGrainId] = createSignal<number | null>(null);
const [analysisConfig, setAnalysisConfig] = createSignal<AnalysisConfigData>({
  fft_size: 2048,
  hop_size: 256,
  onset_threshold: 0.2,
  min_grain_ms: 50,
  max_grain_ms: 1000,
});

// Listen for progress updates
listen<number>("analysis-progress", (event) => {
  setProgress(event.payload);
});

async function analyzeVideo(videoPath: string) {
  setIsAnalyzing(true);
  setProgress(0);

  try {
    const result = await invoke<AnalysisResult>("analyze_video", {
      videoPath,
      config: analysisConfig(),
    });

    setGrains(result.grains);
    setProjection(result.projection);
    setDuration(result.duration_ms);
    setIsLoaded(true);
    setSelectedGrainId(null);
  } catch (error) {
    console.error("Analysis failed:", error);
  } finally {
    setIsAnalyzing(false);
    setProgress(0);
  }
}

async function saveProject(path: string) {
  try {
    await invoke("save_project", { path });
  } catch (error) {
    console.error("Save failed:", error);
  }
}

async function loadProject(path: string) {
  try {
    const result = await invoke<AnalysisResult>("load_project", { path });
    setGrains(result.grains);
    setProjection(result.projection);
    setDuration(result.duration_ms);
    setIsLoaded(true);
    setSelectedGrainId(null);
  } catch (error) {
    console.error("Load failed:", error);
  }
}

function selectGrain(id: number) {
  setSelectedGrainId(id);
}

// Direct accessor for use outside of components (e.g., event listeners)
export function getCorpusGrains() {
  return grains();
}

export function useCorpusStore() {
  return {
    grains,
    projection,
    duration,
    isLoaded,
    isAnalyzing,
    progress,
    selectedGrainId,
    analysisConfig,
    setAnalysisConfig,
    analyzeVideo,
    saveProject,
    loadProject,
    selectGrain,
    grainCount: () => grains().length,
  };
}
