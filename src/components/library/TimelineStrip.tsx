import { Component, For, createMemo, createSignal, onCleanup, onMount } from "solid-js";
import type { GrainInfo } from "../../stores/corpus";
import styles from "./TimelineStrip.module.css";

interface TimelineStripProps {
  grains: GrainInfo[];
  duration: number;
  selectedId: number | null;
  onSelect: (id: number) => void;
}

export const TimelineStrip: Component<TimelineStripProps> = (props) => {
  let containerRef: HTMLDivElement | undefined;
  let timelineRef: HTMLDivElement | undefined;
  const [scale, setScale] = createSignal(1);
  const [scrollLeft, setScrollLeft] = createSignal(0);
  const [viewWidth, setViewWidth] = createSignal(800);

  const pixelsPerMs = () => scale() * 0.1;

  // Only render grains visible in the scroll viewport (+ overscan)
  const visibleGrains = createMemo(() => {
    const ppm = pixelsPerMs();
    const left = scrollLeft();
    const width = viewWidth();
    const overscan = 200; // px
    const minMs = Math.max(0, (left - overscan) / ppm);
    const maxMs = (left + width + overscan) / ppm;

    return props.grains.filter(
      (g) => g.timestamp_ms + g.duration_ms >= minMs && g.timestamp_ms <= maxMs
    );
  });

  const visibleMarkers = createMemo(() => {
    const ppm = pixelsPerMs();
    const left = scrollLeft();
    const width = viewWidth();
    const minSec = Math.max(0, Math.floor(left / ppm / 1000));
    const maxSec = Math.ceil((left + width) / ppm / 1000);
    const markers: number[] = [];
    for (let s = minSec; s <= maxSec; s++) {
      markers.push(s);
    }
    return markers;
  });

  const handleWheel = (e: WheelEvent) => {
    if (e.ctrlKey || e.metaKey) {
      e.preventDefault();
      const delta = e.deltaY > 0 ? 0.9 : 1.1;
      setScale((prev) => Math.min(10, Math.max(0.1, prev * delta)));
    }
  };

  const handleScroll = () => {
    if (timelineRef) {
      setScrollLeft(timelineRef.scrollLeft);
    }
  };

  onMount(() => {
    if (timelineRef) {
      setViewWidth(timelineRef.clientWidth);
      const ro = new ResizeObserver(() => {
        if (timelineRef) setViewWidth(timelineRef.clientWidth);
      });
      ro.observe(timelineRef);
      onCleanup(() => ro.disconnect());
    }
  });

  return (
    <div class={styles.container} ref={containerRef}>
      <div class={styles.header}>
        <span class={styles.label}>Timeline</span>
        <div class={styles.scaleControl}>
          <button
            class={styles.scaleButton}
            onClick={() => setScale((s) => Math.max(0.1, s * 0.8))}
          >
            -
          </button>
          <span class={styles.scaleValue}>{Math.round(scale() * 100)}%</span>
          <button
            class={styles.scaleButton}
            onClick={() => setScale((s) => Math.min(10, s * 1.25))}
          >
            +
          </button>
        </div>
      </div>

      <div
        class={styles.timeline}
        ref={timelineRef}
        onWheel={handleWheel}
        onScroll={handleScroll}
      >
        <div
          class={styles.track}
          style={{ width: `${props.duration * pixelsPerMs()}px` }}
        >
          <For each={visibleGrains()}>
            {(grain) => (
              <div
                class={styles.grain}
                classList={{ [styles.selected]: grain.id === props.selectedId }}
                style={{
                  left: `${grain.timestamp_ms * pixelsPerMs()}px`,
                  width: `${Math.max(2, grain.duration_ms * pixelsPerMs())}px`,
                }}
                onClick={() => props.onSelect(grain.id)}
                title={`Grain ${grain.id}: ${grain.duration_ms.toFixed(0)}ms`}
              />
            )}
          </For>
        </div>

        {/* Time markers */}
        <div class={styles.markers}>
          <For each={visibleMarkers()}>
            {(sec) => (
              <div
                class={styles.marker}
                style={{ left: `${sec * 1000 * pixelsPerMs()}px` }}
              >
                <div class={styles.markerLine} />
                <span class={styles.markerLabel}>{formatTime(sec * 1000)}</span>
              </div>
            )}
          </For>
        </div>
      </div>
    </div>
  );
};

function formatTime(ms: number): string {
  const seconds = Math.floor(ms / 1000);
  const minutes = Math.floor(seconds / 60);
  const secs = seconds % 60;
  return `${minutes}:${secs.toString().padStart(2, "0")}`;
}
