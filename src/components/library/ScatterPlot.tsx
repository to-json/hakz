import { Component, createEffect, createMemo, createSignal, onCleanup, onMount } from "solid-js";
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

  // Memoize projection bounds — only recompute when projection data changes
  const bounds = createMemo(() => {
    const proj = props.projection;
    if (proj.length === 0) return { minX: 0, maxX: 1, minY: 0, maxY: 1 };
    let minX = proj[0][0], maxX = proj[0][0];
    let minY = proj[0][1], maxY = proj[0][1];
    for (let i = 1; i < proj.length; i++) {
      const x = proj[i][0], y = proj[i][1];
      if (x < minX) minX = x;
      if (x > maxX) maxX = x;
      if (y < minY) minY = y;
      if (y > maxY) maxY = y;
    }
    return { minX, maxX, minY, maxY };
  });

  const projectToCanvas = (point: [number, number]) => {
    const { width, height } = getCanvasSize();
    const s = scale();
    const o = offset();
    const padding = 40;
    const { minX, maxX, minY, maxY } = bounds();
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
    const hitRadiusSq = hitRadius * hitRadius;
    for (let i = 0; i < props.grains.length; i++) {
      if (i >= props.projection.length) continue;
      const { x, y } = projectToCanvas(props.projection[i]);
      const dx = canvasX - x;
      const dy = canvasY - y;
      if (dx * dx + dy * dy < hitRadiusSq) {
        return props.grains[i].id;
      }
    }
    return null;
  };

  // Cache CSS colors so we don't call getComputedStyle per-grain
  let bgColor = "#000";
  let accentColor = "#fff";
  let hoverColor = "#aaa";
  let pointColor = "#666";

  const cacheColors = () => {
    const cs = getComputedStyle(document.body);
    bgColor = cs.getPropertyValue("--color-bg-primary");
    accentColor = cs.getPropertyValue("--color-accent");
    hoverColor = cs.getPropertyValue("--color-scatter-hover");
    pointColor = cs.getPropertyValue("--color-scatter-point");
  };

  const draw = () => {
    const canvas = canvasRef;
    if (!canvas) return;

    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const { width, height } = getCanvasSize();
    canvas.width = width;
    canvas.height = height;

    ctx.fillStyle = bgColor;
    ctx.fillRect(0, 0, width, height);

    const currentHoveredId = hoveredId();
    const currentSelectedId = props.selectedId;

    // Draw normal points first, then hovered/selected on top
    ctx.globalAlpha = 0.6;
    ctx.fillStyle = pointColor;
    for (let i = 0; i < props.grains.length; i++) {
      if (i >= props.projection.length) continue;
      const grain = props.grains[i];
      if (grain.id === currentSelectedId || grain.id === currentHoveredId) continue;

      const { x, y } = projectToCanvas(props.projection[i]);
      const radius = 3 * (1 + grain.rms * 3);

      ctx.beginPath();
      ctx.arc(x, y, radius, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.globalAlpha = 1;

    // Draw hovered/selected on top
    for (let i = 0; i < props.grains.length; i++) {
      if (i >= props.projection.length) continue;
      const grain = props.grains[i];
      const isSelected = grain.id === currentSelectedId;
      const isHovered = grain.id === currentHoveredId;
      if (!isSelected && !isHovered) continue;

      const { x, y } = projectToCanvas(props.projection[i]);
      const baseRadius = 3 * (1 + grain.rms * 3);
      const radius = baseRadius * (isSelected ? 1.5 : 1.3);

      ctx.beginPath();
      ctx.arc(x, y, radius, 0, Math.PI * 2);
      ctx.fillStyle = isSelected ? accentColor : hoverColor;
      ctx.fill();
    }
  };

  let mouseMoveRaf: number | null = null;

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
      if (mouseMoveRaf === null) {
        mouseMoveRaf = requestAnimationFrame(() => {
          mouseMoveRaf = null;
          draw();
        });
      }
    } else {
      // Throttle hit-testing to rAF
      if (mouseMoveRaf === null) {
        mouseMoveRaf = requestAnimationFrame(() => {
          mouseMoveRaf = null;
          const id = findGrainAt(x, y);
          if (id !== hoveredId()) {
            setHoveredId(id);
            canvas.style.cursor = id !== null ? "pointer" : "grab";
            draw();
          }
        });
      }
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
    cacheColors();
    draw();
    window.addEventListener("resize", draw);
    window.addEventListener("mouseup", handleMouseUp);
  });

  onCleanup(() => {
    window.removeEventListener("resize", draw);
    window.removeEventListener("mouseup", handleMouseUp);
    if (mouseMoveRaf !== null) cancelAnimationFrame(mouseMoveRaf);
  });

  createEffect(() => {
    // Redraw when data changes
    props.grains;
    props.projection;
    props.selectedId;
    cacheColors();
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
