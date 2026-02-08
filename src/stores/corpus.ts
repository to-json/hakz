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
  source_index: number;
}

interface AnalysisResult {
  grain_count: number;
  duration_ms: number;
  video_width: number;
  video_height: number;
  grains: GrainInfo[];
  projection: [number, number][];
}

interface PrepareResult {
  bpm: number;
  bpm_confidence: number;
  duration_ms: number;
  video_width: number;
  video_height: number;
}

const [grains, setGrains] = createSignal<GrainInfo[]>([]);
const [projection, setProjection] = createSignal<[number, number][]>([]);
const [duration, setDuration] = createSignal(0);
const [isLoaded, setIsLoaded] = createSignal(false);
const [isAnalyzing, setIsAnalyzing] = createSignal(false);
const [isPreparing, setIsPreparing] = createSignal(false);
const [isPrepared, setIsPrepared] = createSignal(false);
const [progress, setProgress] = createSignal(0);
const [selectedGrainId, setSelectedGrainId] = createSignal<number | null>(null);
const [detectedBpm, setDetectedBpm] = createSignal<number | null>(null);
const [adjustedBpm, setAdjustedBpmRaw] = createSignal<number | null>(null);
const [bpmConfidence, setBpmConfidence] = createSignal(0);
const [videoPath, setVideoPath] = createSignal<string | null>(null);
const [analysisConfig, setAnalysisConfig] = createSignal<AnalysisConfigData>({
  fft_size: 2048,
  hop_size: 256,
  onset_threshold: 0.2,
  min_grain_ms: 50,
  max_grain_ms: 1000,
});

export type NoteDivision = "32nd" | "16th" | "8th" | "quarter" | "half" | "whole";

// Beats per note division (relative to quarter note = 1 beat)
const divisionBeats: Record<NoteDivision, number> = {
  "32nd": 1 / 8,
  "16th": 1 / 4,
  "8th": 1 / 2,
  "quarter": 1,
  "half": 2,
  "whole": 4,
};

const [noteDivision, setNoteDivisionRaw] = createSignal<NoteDivision>("16th");

function noteDurationMs(bpm: number, division: NoteDivision): number {
  // One beat = 60000 / bpm ms
  return Math.round((60000 / bpm) * divisionBeats[division]);
}

function applyNoteDuration() {
  const bpm = adjustedBpm();
  const div = noteDivision();
  if (bpm && bpm > 0) {
    setAnalysisConfig((c) => ({ ...c, min_grain_ms: noteDurationMs(bpm, div) }));
  }
}

function setAdjustedBpm(bpm: number) {
  setAdjustedBpmRaw(bpm);
  applyNoteDuration();
}

function setNoteDivision(div: NoteDivision) {
  setNoteDivisionRaw(div);
  applyNoteDuration();
}

// Listen for progress updates
listen<number>("analysis-progress", (event) => {
  setProgress(event.payload);
});

async function prepareVideo(path: string) {
  setIsPreparing(true);
  setProgress(0);
  setVideoPath(path);

  try {
    const result = await invoke<PrepareResult>("prepare_video", {
      videoPath: path,
    });

    setDetectedBpm(result.bpm);
    setAdjustedBpm(result.bpm);
    setBpmConfidence(result.bpm_confidence);
    setDuration(result.duration_ms);
    setIsPrepared(true);
  } catch (error) {
    console.error("Preparation failed:", error);
  } finally {
    setIsPreparing(false);
    setProgress(0);
  }
}

async function analyzeVideo() {
  setIsAnalyzing(true);
  setProgress(0);

  try {
    const command = isLoaded() ? "add_to_corpus" : "analyze_video";
    const result = await invoke<AnalysisResult>(command, {
      videoPath: videoPath(),
      config: analysisConfig(),
    });

    setGrains(result.grains);
    setProjection(result.projection);
    setDuration(result.duration_ms);
    setIsLoaded(true);
    setIsPrepared(false);
    setSelectedGrainId(null);
  } catch (error) {
    console.error("Analysis failed:", error);
  } finally {
    setIsAnalyzing(false);
    setProgress(0);
  }
}

function cancelAdd() {
  setIsPrepared(false);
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
    setIsPrepared(false);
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
    isPreparing,
    isPrepared,
    progress,
    selectedGrainId,
    detectedBpm,
    adjustedBpm,
    setAdjustedBpm,
    bpmConfidence,
    noteDivision,
    setNoteDivision,
    analysisConfig,
    setAnalysisConfig,
    prepareVideo,
    analyzeVideo,
    cancelAdd,
    saveProject,
    loadProject,
    selectGrain,
    grainCount: () => grains().length,
  };
}
