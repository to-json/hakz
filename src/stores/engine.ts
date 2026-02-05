import { createSignal } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import type { EngineParams } from "../components/perform/Sliders";
import { getCorpusGrains } from "./corpus";

const [isRunning, setIsRunning] = createSignal(false);
const [currentGrainId, setCurrentGrainId] = createSignal<number | null>(null);
const [currentFrameUrl, setCurrentFrameUrl] = createSignal<string | null>(null);
const [matchConfidence, setMatchConfidence] = createSignal(0);
const [inputWaveform, setInputWaveform] = createSignal<number[]>([]);
const [inputDevice, setInputDevice] = createSignal("default");
const [outputDevice, setOutputDevice] = createSignal("default");
const PARAMS_STORAGE_KEY = "hakz-engine-params";

function loadSavedParams(): EngineParams {
  const defaults: EngineParams = {
    input_gain: 1.0,
    output_gain: 1.0,
    continuity_weight: 0.5,
    match_threshold: 0.1,
    min_hold_ms: 100,
    crossfade_ms: 20,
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

// Listen for match events from backend
listen<{ grain_id: number; distance: number; timestamp_ms: number }>(
  "grain-match",
  (event) => {
    const { grain_id, distance } = event.payload;
    setCurrentGrainId(grain_id);
    // Convert distance to confidence (inverse, bounded 0-1)
    const confidence = Math.max(0, 1 - distance / 10);
    setMatchConfidence(confidence);

    // Get frame URL from corpus grain thumbnails
    const grains = getCorpusGrains();
    const grain = grains.find((g) => g.id === grain_id);
    if (grain?.thumbnail) {
      setCurrentFrameUrl(grain.thumbnail);
    }
  }
);

// Listen for waveform updates
listen<{ samples: number[] }>("input-waveform", (event) => {
  setInputWaveform(event.payload.samples);
});

async function start() {
  try {
    await invoke("start_engine", {
      inputId: inputDevice(),
      outputId: outputDevice(),
    });
    setIsRunning(true);
  } catch (error) {
    console.error("Failed to start engine:", error);
    throw error;
  }
}

async function stop() {
  try {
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
    params,
    start,
    stop,
    setParams,
    setDevices,
    popOutVideo,
  };
}
