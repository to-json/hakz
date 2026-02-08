import { createSignal } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import type { EngineParams } from "../components/perform/Sliders";
import { getCorpusGrains } from "./corpus";
import { openAudioFile } from "../lib/tauri";

const [isRunning, setIsRunning] = createSignal(false);
const [currentGrainId, setCurrentGrainId] = createSignal<number | null>(null);
const [currentFrameUrl, setCurrentFrameUrl] = createSignal<string | null>(null);
const [matchConfidence, setMatchConfidence] = createSignal(0);
const [inputWaveform, setInputWaveform] = createSignal<number[]>([]);
const [inputDevice, setInputDevice] = createSignal("default");
const [outputDevice, setOutputDevice] = createSignal("default");
const [audioFilePath, setAudioFilePath] = createSignal<string | null>(null);
const [audioFileName, setAudioFileName] = createSignal<string | null>(null);
const PARAMS_STORAGE_KEY = "hakz-engine-params";

// Live frame seeking state
let frameRequestCounter = 0;
let frameInFlight = false;
let currentGrainStartWall = 0;
let currentGrainTimestampMs = 0;
let currentGrainDurationMs = 0;
let currentSourceIndex = 0;
let frameRafId: number | null = null;

function loadSavedParams(): EngineParams {
  const defaults: EngineParams = {
    input_gain: 1.0,
    output_gain: 1.0,
    continuity_weight: 0.5,
    match_threshold: 0.1,
    min_hold_ms: 100,
    crossfade_ms: 20,
    min_rms: 0.01,
  };
  try {
    const saved = localStorage.getItem(PARAMS_STORAGE_KEY);
    if (saved) {
      return { ...defaults, ...JSON.parse(saved) };
    }
  } catch (e) {
    console.error("Failed to load saved params:", e);
  }
  return defaults;
}

const [params, setParamsSignal] = createSignal<EngineParams>(loadSavedParams());

// Request a video frame at the given timestamp, with backpressure + staleness guard.
// Only one request can be in flight at a time — this prevents flooding the backend
// with 60fps decode requests that pile up and stall the tokio runtime.
function requestVideoFrame(videoMs: number, sourceIndex: number) {
  if (frameInFlight) return;
  frameInFlight = true;
  const reqId = ++frameRequestCounter;
  invoke<string>("get_video_frame", { timestampMs: videoMs, sourceIndex })
    .then((url) => {
      if (reqId === frameRequestCounter) {
        setCurrentFrameUrl(url);
      }
    })
    .catch((err) => {
      console.error("Frame request failed:", err);
    })
    .finally(() => {
      frameInFlight = false;
    });
}

// Continuously seek within the current grain's video span
function startFrameLoop() {
  stopFrameLoop();
  function tick() {
    if (!isRunning()) return;
    const elapsed = performance.now() - currentGrainStartWall;
    // Clamp to grain duration so we don't overshoot
    const offset = Math.min(elapsed, currentGrainDurationMs);
    const videoMs = currentGrainTimestampMs + offset;
    requestVideoFrame(videoMs, currentSourceIndex);
    frameRafId = requestAnimationFrame(tick);
  }
  frameRafId = requestAnimationFrame(tick);
}

function stopFrameLoop() {
  if (frameRafId !== null) {
    cancelAnimationFrame(frameRafId);
    frameRafId = null;
  }
}

// Listen for match events from backend
listen<{ grain_id: number; distance: number; timestamp_ms: number; source_index: number }>(
  "grain-match",
  (event) => {
    const { grain_id, distance, timestamp_ms, source_index } = event.payload;
    setCurrentGrainId(grain_id);
    // Convert distance to confidence (inverse, bounded 0-1)
    const confidence = Math.max(0, 1 - distance / 10);
    setMatchConfidence(confidence);

    // Update grain tracking for live frame seeking
    const grains = getCorpusGrains();
    const grain = grains.find((g) => g.id === grain_id);
    currentGrainTimestampMs = timestamp_ms;
    currentGrainDurationMs = grain?.duration_ms ?? 100;
    currentSourceIndex = source_index;
    currentGrainStartWall = performance.now();

    // Immediately request the first frame for this grain
    requestVideoFrame(timestamp_ms, source_index);
  }
);

// Listen for waveform updates
listen<{ samples: number[] }>("input-waveform", (event) => {
  setInputWaveform(event.payload.samples);
});

async function loadAudioFile() {
  const path = await openAudioFile();
  if (path) {
    setAudioFilePath(path);
    // Extract filename from path
    const name = path.split("/").pop()?.split("\\").pop() ?? path;
    setAudioFileName(name);
  }
}

function clearAudioFile() {
  setAudioFilePath(null);
  setAudioFileName(null);
}

async function start() {
  try {
    await invoke("start_engine", {
      inputId: inputDevice(),
      outputId: outputDevice(),
      audioFilePath: audioFilePath(),
    });
    setIsRunning(true);
    startFrameLoop();
  } catch (error) {
    console.error("Failed to start engine:", error);
    throw error;
  }
}

async function stop() {
  try {
    stopFrameLoop();
    frameRequestCounter++;  // invalidate any in-flight requests
    await invoke("stop_engine");
    setIsRunning(false);
    setCurrentGrainId(null);
    setCurrentFrameUrl(null);
    setMatchConfidence(0);
    setInputWaveform([]);
  } catch (error) {
    console.error("Failed to stop engine:", error);
  }
}

async function setParams(newParams: Partial<EngineParams>) {
  const updated = { ...params(), ...newParams };
  setParamsSignal(updated);

  // Save to localStorage
  try {
    localStorage.setItem(PARAMS_STORAGE_KEY, JSON.stringify(updated));
  } catch (e) {
    console.error("Failed to save params:", e);
  }

  try {
    await invoke("set_engine_params", { params: updated });
  } catch (error) {
    console.error("Failed to set params:", error);
  }
}

async function popOutVideo() {
  try {
    const webview = new WebviewWindow("video-popout", {
      title: "HaKZ Video",
      width: 1280,
      height: 720,
      decorations: false,
      center: true,
      url: "/video-window.html",
    });

    webview.once("tauri://created", () => {
      console.log("Video window created");
    });

    webview.once("tauri://error", (e) => {
      console.error("Failed to create video window:", e);
    });
  } catch (error) {
    console.error("Failed to pop out video:", error);
  }
}

function setDevices(input: string, output: string) {
  setInputDevice(input);
  setOutputDevice(output);
}

export function useEngineStore() {
  return {
    isRunning,
    currentGrainId,
    currentFrameUrl,
    matchConfidence,
    inputWaveform,
    inputDevice,
    outputDevice,
    audioFilePath,
    audioFileName,
    params,
    start,
    stop,
    setParams,
    setDevices,
    popOutVideo,
    loadAudioFile,
    clearAudioFile,
  };
}
