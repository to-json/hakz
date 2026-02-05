import { Component, For, createSignal } from "solid-js";
import type { GrainInfo } from "../../stores/corpus";
import styles from "./GrainTable.module.css";

interface GrainTableProps {
  grains: GrainInfo[];
  selectedId: number | null;
  onSelect: (id: number) => void;
}

type SortKey = "id" | "timestamp_ms" | "duration_ms" | "rms" | "centroid";
type SortDir = "asc" | "desc";

export const GrainTable: Component<GrainTableProps> = (props) => {
  const [sortKey, setSortKey] = createSignal<SortKey>("id");
  const [sortDir, setSortDir] = createSignal<SortDir>("asc");

  const sortedGrains = () => {
    const key = sortKey();
    const dir = sortDir();
    return [...props.grains].sort((a, b) => {
      const aVal = a[key];
      const bVal = b[key];
      const cmp = aVal < bVal ? -1 : aVal > bVal ? 1 : 0;
      return dir === "asc" ? cmp : -cmp;
    });
  };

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

  return (
    <div class={styles.container}>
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
          <For each={sortedGrains()}>
            {(grain) => (
              <tr
                class={styles.row}
                classList={{ [styles.selected]: grain.id === props.selectedId }}
                onClick={() => props.onSelect(grain.id)}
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
                    />
                  )}
                </td>
              </tr>
            )}
          </For>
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
