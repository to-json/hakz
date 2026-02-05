import { Component, createEffect, createSignal, onCleanup, onMount } from "solid-js";
import type { GrainInfo } from "../../stores/corpus";
import styles from "./ScatterPlot.module.css";

interface ScatterPlotProps {
  grains: GrainInfo[];
  projection: [number, number][];
  selectedId: number | null;
  onSelect: (id: number) => void;
}

export const ScatterPlot: Component<ScatterPlotProps> = (props) => {
  let canvasRef: HTMLCanvasElement | undefined;
  let containerRef: HTMLDivElement | undefined;

  const [offset, setOffset] = createSignal({ x: 0, y: 0 });
  const [scale, setScale] = createSignal(1);
  const [hoveredId, setHoveredId] = createSignal<number | null>(null);
  const [isDragging, setIsDragging] = createSignal(false);
  const [dragStart, setDragStart] = createSignal({ x: 0, y: 0 });

  const getCanvasSize = () => {
    if (!containerRef) return { width: 800, height: 600 };
    return {
      width: containerRef.clientWidth,
      height: containerRef.clientHeight,
    };
  };

  const projectToCanvas = (point: [number, number]) => {
    const { width, height } = getCanvasSize();
    const s = scale();
    const o = offset();
    const padding = 40;

    // Find bounds
    const xs = props.projection.map((p) => p[0]);
    const ys = props.projection.map((p) => p[1]);
    const minX = Math.min(...xs);
    const maxX = Math.max(...xs);
    const minY = Math.min(...ys);
    const maxY = Math.max(...ys);
    const rangeX = maxX - minX || 1;
    const rangeY = maxY - minY || 1;

    const x = ((point[0] - minX) / rangeX) * (width - padding * 2) + padding;
    const y = ((point[1] - minY) / rangeY) * (height - padding * 2) + padding;

    return {
      x: (x + o.x) * s + (width * (1 - s)) / 2,
      y: (y + o.y) * s + (height * (1 - s)) / 2,
    };
  };

  const findGrainAt = (canvasX: number, canvasY: number): number | null => {
    const hitRadius = 10;
    for (let i = 0; i < props.grains.length; i++) {
      if (i >= props.projection.length) continue;
      const { x, y } = projectToCanvas(props.projection[i]);
      const dx = canvasX - x;
      const dy = canvasY - y;
      if (dx * dx + dy * dy < hitRadius * hitRadius) {
        return props.grains[i].id;
      }
    }
    return null;
  };

  const draw = () => {
    const canvas = canvasRef;
    if (!canvas) return;

    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const { width, height } = getCanvasSize();
    canvas.width = width;
    canvas.height = height;

    // Clear
    ctx.fillStyle = getComputedStyle(document.body).getPropertyValue("--color-bg-primary");
    ctx.fillRect(0, 0, width, height);

    // Draw points
    for (let i = 0; i < props.grains.length; i++) {
      if (i >= props.projection.length) continue;

      const grain = props.grains[i];
      const { x, y } = projectToCanvas(props.projection[i]);

      const isSelected = grain.id === props.selectedId;
      const isHovered = grain.id === hoveredId();

      // Size based on RMS (loudness)
      const baseRadius = 3;
      const sizeScale = 1 + grain.rms * 3;
      const radius = baseRadius * sizeScale * (isSelected ? 1.5 : isHovered ? 1.3 : 1);

      ctx.beginPath();
      ctx.arc(x, y, radius, 0, Math.PI * 2);

      if (isSelected) {
        ctx.fillStyle = getComputedStyle(document.body).getPropertyValue("--color-accent");
      } else if (isHovered) {
        ctx.fillStyle = getComputedStyle(document.body).getPropertyValue("--color-scatter-hover");
      } else {
        ctx.fillStyle = getComputedStyle(document.body).getPropertyValue("--color-scatter-point");
        ctx.globalAlpha = 0.6;
      }

      ctx.fill();
      ctx.globalAlpha = 1;
    }
  };

  const handleMouseMove = (e: MouseEvent) => {
    const canvas = canvasRef;
    if (!canvas) return;

    const rect = canvas.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;

    if (isDragging()) {
      const start = dragStart();
      setOffset((prev) => ({
        x: prev.x + (x - start.x) / scale(),
        y: prev.y + (y - start.y) / scale(),
      }));
      setDragStart({ x, y });
      draw();
    } else {
      const id = findGrainAt(x, y);
      setHoveredId(id);
      canvas.style.cursor = id !== null ? "pointer" : "grab";
      draw();
    }
  };

  const handleMouseDown = (e: MouseEvent) => {
    const canvas = canvasRef;
    if (!canvas) return;

    const rect = canvas.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;

    const id = findGrainAt(x, y);
    if (id !== null) {
      props.onSelect(id);
    } else {
      setIsDragging(true);
      setDragStart({ x, y });
      canvas.style.cursor = "grabbing";
    }
  };

  const handleMouseUp = () => {
    setIsDragging(false);
    if (canvasRef) {
      canvasRef.style.cursor = hoveredId() !== null ? "pointer" : "grab";
    }
  };

  const handleWheel = (e: WheelEvent) => {
    e.preventDefault();
    const delta = e.deltaY > 0 ? 0.9 : 1.1;
    setScale((prev) => Math.min(5, Math.max(0.5, prev * delta)));
    draw();
  };

  onMount(() => {
    draw();
    window.addEventListener("resize", draw);
    window.addEventListener("mouseup", handleMouseUp);
  });

  onCleanup(() => {
    window.removeEventListener("resize", draw);
    window.removeEventListener("mouseup", handleMouseUp);
  });

  createEffect(() => {
    // Redraw when data changes
    props.grains;
    props.projection;
    props.selectedId;
    draw();
  });

  return (
    <div class={styles.container} ref={containerRef}>
      <canvas
        ref={canvasRef}
        class={styles.canvas}
        onMouseMove={handleMouseMove}
        onMouseDown={handleMouseDown}
        onWheel={handleWheel}
      />
      <div class={styles.controls}>
        <button
          class={styles.zoomButton}
          onClick={() => {
            setScale(1);
            setOffset({ x: 0, y: 0 });
            draw();
          }}
        >
          Reset View
        </button>
      </div>
    </div>
  );
};
