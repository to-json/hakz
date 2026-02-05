import { createSignal } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import type { EngineParams } from "../components/perform/Sliders";

const [isRunning, setIsRunning] = createSignal(false);
const [currentGrainId, setCurrentGrainId] = createSignal<number | null>(null);
const [currentFrameUrl, setCurrentFrameUrl] = createSignal<string | null>(null);
const [matchConfidence, setMatchConfidence] = createSignal(0);
const [inputWaveform, setInputWaveform] = createSignal<number[]>([]);
const [params, setParamsSignal] = createSignal<EngineParams>({
  input_gain: 1.0,
  output_gain: 1.0,
  continuity_weight: 0.5,
  match_threshold: 0.1,
});

// Listen for match events from backend
listen<{ grain_id: number; confidence: number; frame_url: string }>(
  "grain-match",
  (event) => {
    setCurrentGrainId(event.payload.grain_id);
    setMatchConfidence(event.payload.confidence);
    if (event.payload.frame_url) {
      setCurrentFrameUrl(event.payload.frame_url);
    }
  }
);

// Listen for waveform updates
listen<number[]>("input-waveform", (event) => {
  setInputWaveform(event.payload);
});

async function start() {
  try {
    await invoke("start_engine");
    setIsRunning(true);
  } catch (error) {
    console.error("Failed to start engine:", error);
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

export function useEngineStore() {
  return {
    isRunning,
    currentGrainId,
    currentFrameUrl,
    matchConfidence,
    inputWaveform,
    params,
    start,
    stop,
    setParams,
    popOutVideo,
  };
}
