import { Component, createEffect, onMount } from "solid-js";
import styles from "./Waveform.module.css";

interface WaveformProps {
  samples: number[];
  label: string;
}

export const Waveform: Component<WaveformProps> = (props) => {
  let canvasRef: HTMLCanvasElement | undefined;
  let containerRef: HTMLDivElement | undefined;

  const draw = () => {
    const canvas = canvasRef;
    const container = containerRef;
    if (!canvas || !container) return;

    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const width = container.clientWidth;
    const height = container.clientHeight;
    canvas.width = width;
    canvas.height = height;

    const samples = props.samples;
    if (samples.length === 0) {
      // Draw empty state
      ctx.fillStyle = getComputedStyle(document.body).getPropertyValue(
        "--color-bg-primary"
      );
      ctx.fillRect(0, 0, width, height);
      return;
    }

    // Clear
    ctx.fillStyle = getComputedStyle(document.body).getPropertyValue(
      "--color-bg-primary"
    );
    ctx.fillRect(0, 0, width, height);

    // Draw center line
    ctx.strokeStyle = getComputedStyle(document.body).getPropertyValue(
      "--color-border-subtle"
    );
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(0, height / 2);
    ctx.lineTo(width, height / 2);
    ctx.stroke();

    // Draw waveform
    ctx.strokeStyle = getComputedStyle(document.body).getPropertyValue(
      "--color-waveform"
    );
    ctx.lineWidth = 1;
    ctx.beginPath();

    const samplesPerPixel = Math.ceil(samples.length / width);
    const centerY = height / 2;
    const amplitude = height / 2 - 4;

    for (let x = 0; x < width; x++) {
      const startIdx = x * samplesPerPixel;
      const endIdx = Math.min(startIdx + samplesPerPixel, samples.length);

      let min = 0;
      let max = 0;
      for (let i = startIdx; i < endIdx; i++) {
        const sample = samples[i];
        if (sample < min) min = sample;
        if (sample > max) max = sample;
      }

      const y1 = centerY - max * amplitude;
      const y2 = centerY - min * amplitude;

      if (x === 0) {
        ctx.moveTo(x, y1);
      }
      ctx.lineTo(x, y1);
      ctx.lineTo(x, y2);
    }

    ctx.stroke();
  };

  onMount(() => {
    draw();
    window.addEventListener("resize", draw);
    return () => window.removeEventListener("resize", draw);
  });

  createEffect(() => {
    props.samples;
    draw();
  });

  return (
    <div class={styles.container} ref={containerRef}>
      <canvas ref={canvasRef} class={styles.canvas} />
      <span class={styles.label}>{props.label}</span>
    </div>
  );
};
