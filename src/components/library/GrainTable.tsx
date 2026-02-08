import { Component, For, createMemo, createSignal, onCleanup, onMount } from "solid-js";
import type { GrainInfo } from "../../stores/corpus";
import styles from "./GrainTable.module.css";

interface GrainTableProps {
  grains: GrainInfo[];
  selectedId: number | null;
  onSelect: (id: number) => void;
}

type SortKey = "id" | "timestamp_ms" | "duration_ms" | "rms" | "centroid";
type SortDir = "asc" | "desc";

const ROW_HEIGHT = 32;
const OVERSCAN = 10;

export const GrainTable: Component<GrainTableProps> = (props) => {
  let containerRef: HTMLDivElement | undefined;
  const [sortKey, setSortKey] = createSignal<SortKey>("id");
  const [sortDir, setSortDir] = createSignal<SortDir>("asc");
  const [scrollTop, setScrollTop] = createSignal(0);
  const [viewHeight, setViewHeight] = createSignal(400);

  const sortedGrains = createMemo(() => {
    const key = sortKey();
    const dir = sortDir();
    return [...props.grains].sort((a, b) => {
      const aVal = a[key];
      const bVal = b[key];
      const cmp = aVal < bVal ? -1 : aVal > bVal ? 1 : 0;
      return dir === "asc" ? cmp : -cmp;
    });
  });

  const visibleRange = createMemo(() => {
    const top = scrollTop();
    const height = viewHeight();
    const start = Math.max(0, Math.floor(top / ROW_HEIGHT) - OVERSCAN);
    const end = Math.min(
      sortedGrains().length,
      Math.ceil((top + height) / ROW_HEIGHT) + OVERSCAN
    );
    return { start, end };
  });

  const visibleGrains = createMemo(() => {
    const { start, end } = visibleRange();
    return sortedGrains().slice(start, end);
  });

  const handleSort = (key: SortKey) => {
    if (sortKey() === key) {
      setSortDir((d) => (d === "asc" ? "desc" : "asc"));
    } else {
      setSortKey(key);
      setSortDir("asc");
    }
  };

  const SortIndicator = (key: SortKey) => {
    if (sortKey() !== key) return null;
    return sortDir() === "asc" ? " ▲" : " ▼";
  };

  const handleScroll = () => {
    if (containerRef) {
      setScrollTop(containerRef.scrollTop);
    }
  };

  onMount(() => {
    if (containerRef) {
      setViewHeight(containerRef.clientHeight);
      const ro = new ResizeObserver(() => {
        if (containerRef) setViewHeight(containerRef.clientHeight);
      });
      ro.observe(containerRef);
      onCleanup(() => ro.disconnect());
    }
  });

  return (
    <div class={styles.container} ref={containerRef} onScroll={handleScroll}>
      <table class={styles.table}>
        <thead>
          <tr>
            <th onClick={() => handleSort("id")}>
              ID{SortIndicator("id")}
            </th>
            <th onClick={() => handleSort("timestamp_ms")}>
              Time{SortIndicator("timestamp_ms")}
            </th>
            <th onClick={() => handleSort("duration_ms")}>
              Duration{SortIndicator("duration_ms")}
            </th>
            <th onClick={() => handleSort("rms")}>
              Loudness{SortIndicator("rms")}
            </th>
            <th onClick={() => handleSort("centroid")}>
              Brightness{SortIndicator("centroid")}
            </th>
            <th>Preview</th>
          </tr>
        </thead>
        <tbody>
          {/* Spacer for items above viewport */}
          <tr style={{ height: `${visibleRange().start * ROW_HEIGHT}px` }} />
          <For each={visibleGrains()}>
            {(grain) => (
              <tr
                class={styles.row}
                classList={{ [styles.selected]: grain.id === props.selectedId }}
                onClick={() => props.onSelect(grain.id)}
                style={{ height: `${ROW_HEIGHT}px` }}
              >
                <td class={styles.mono}>{grain.id}</td>
                <td class={styles.mono}>{formatTime(grain.timestamp_ms)}</td>
                <td class={styles.mono}>{grain.duration_ms.toFixed(0)}ms</td>
                <td>
                  <div class={styles.meter}>
                    <div
                      class={styles.meterFill}
                      style={{ width: `${grain.rms * 100}%` }}
                    />
                  </div>
                </td>
                <td>
                  <div class={styles.meter}>
                    <div
                      class={styles.meterFill}
                      classList={{ [styles.brightness]: true }}
                      style={{ width: `${grain.centroid * 100}%` }}
                    />
                  </div>
                </td>
                <td>
                  {grain.thumbnail && (
                    <img
                      src={grain.thumbnail}
                      alt=""
                      class={styles.thumbnail}
                      loading="lazy"
                    />
                  )}
                </td>
              </tr>
            )}
          </For>
          {/* Spacer for items below viewport */}
          <tr style={{ height: `${Math.max(0, (sortedGrains().length - visibleRange().end) * ROW_HEIGHT)}px` }} />
        </tbody>
      </table>
    </div>
  );
};

function formatTime(ms: number): string {
  const seconds = ms / 1000;
  const minutes = Math.floor(seconds / 60);
  const secs = (seconds % 60).toFixed(2);
  return `${minutes}:${secs.padStart(5, "0")}`;
}
