import { Component, createEffect, onMount } from "solid-js";
import type { GrainInfo } from "../../stores/corpus";
import styles from "./CorpusIndicator.module.css";

interface CorpusIndicatorProps {
  grains: GrainInfo[];
  projection: [number, number][];
  currentId: number | null;
  matchConfidence: number;
}

export const CorpusIndicator: Component<CorpusIndicatorProps> = (props) => {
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

    // Clear
    ctx.fillStyle = getComputedStyle(document.body).getPropertyValue(
      "--color-bg-primary"
    );
    ctx.fillRect(0, 0, width, height);

    if (props.projection.length === 0) return;

    // Calculate bounds
    const xs = props.projection.map((p) => p[0]);
    const ys = props.projection.map((p) => p[1]);
    const minX = Math.min(...xs);
    const maxX = Math.max(...xs);
    const minY = Math.min(...ys);
    const maxY = Math.max(...ys);
    const rangeX = maxX - minX || 1;
    const rangeY = maxY - minY || 1;

    const padding = 10;

    const projectToCanvas = (point: [number, number]) => ({
      x: ((point[0] - minX) / rangeX) * (width - padding * 2) + padding,
      y: ((point[1] - minY) / rangeY) * (height - padding * 2) + padding,
    });

    // Draw all points dimmed
    ctx.fillStyle = getComputedStyle(document.body).getPropertyValue(
      "--color-grain-inactive"
    );

    for (let i = 0; i < props.grains.length && i < props.projection.length; i++) {
      const { x, y } = projectToCanvas(props.projection[i]);
      ctx.beginPath();
      ctx.arc(x, y, 2, 0, Math.PI * 2);
      ctx.fill();
    }

    // Draw current position highlighted
    if (props.currentId !== null) {
      const idx = props.grains.findIndex((g) => g.id === props.currentId);
      if (idx >= 0 && idx < props.projection.length) {
        const { x, y } = projectToCanvas(props.projection[idx]);

        // Glow effect
        const gradient = ctx.createRadialGradient(x, y, 0, x, y, 20);
        gradient.addColorStop(
          0,
          getComputedStyle(document.body).getPropertyValue("--color-accent")
        );
        gradient.addColorStop(1, "transparent");
        ctx.fillStyle = gradient;
        ctx.beginPath();
        ctx.arc(x, y, 20, 0, Math.PI * 2);
        ctx.fill();

        // Center point
        ctx.fillStyle = getComputedStyle(document.body).getPropertyValue(
          "--color-accent"
        );
        ctx.beginPath();
        ctx.arc(x, y, 4, 0, Math.PI * 2);
        ctx.fill();
      }
    }
  };

  onMount(() => {
    draw();
    window.addEventListener("resize", draw);
    return () => window.removeEventListener("resize", draw);
  });

  createEffect(() => {
    props.currentId;
    props.grains;
    props.projection;
    draw();
  });

  return (
    <div class={styles.container} ref={containerRef}>
      <canvas ref={canvasRef} class={styles.canvas} />
      <div class={styles.info}>
        <span class={styles.label}>Position</span>
        <div class={styles.confidence}>
          <span class={styles.confidenceLabel}>Confidence</span>
          <div class={styles.confidenceBar}>
            <div
              class={styles.confidenceFill}
              style={{ width: `${props.matchConfidence * 100}%` }}
            />
          </div>
        </div>
      </div>
    </div>
  );
};
