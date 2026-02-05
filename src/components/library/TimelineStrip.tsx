import { Component, For, createSignal } from "solid-js";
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
  const [scale, setScale] = createSignal(1);

  const pixelsPerMs = () => (scale() * 0.1); // 0.1 pixels per ms at scale 1

  const handleWheel = (e: WheelEvent) => {
    if (e.ctrlKey || e.metaKey) {
      e.preventDefault();
      const delta = e.deltaY > 0 ? 0.9 : 1.1;
      setScale((prev) => Math.min(10, Math.max(0.1, prev * delta)));
    }
  };

  return (
    <div class={styles.container}>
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
        ref={containerRef}
        onWheel={handleWheel}
      >
        <div
          class={styles.track}
          style={{ width: `${props.duration * pixelsPerMs()}px` }}
        >
          <For each={props.grains}>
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
              >
                {grain.thumbnail && (
                  <img
                    src={grain.thumbnail}
                    alt=""
                    class={styles.thumbnail}
                  />
                )}
              </div>
            )}
          </For>
        </div>

        {/* Time markers */}
        <div class={styles.markers}>
          <For each={Array.from({ length: Math.ceil(props.duration / 1000) + 1 })}>
            {(_, i) => (
              <div
                class={styles.marker}
                style={{ left: `${i() * 1000 * pixelsPerMs()}px` }}
              >
                <div class={styles.markerLine} />
                <span class={styles.markerLabel}>{formatTime(i() * 1000)}</span>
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
