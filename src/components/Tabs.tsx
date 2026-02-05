import { Component, For } from "solid-js";
import type { TabId } from "../App";
import styles from "./Tabs.module.css";

interface TabsProps {
  activeTab: TabId;
  onTabChange: (tab: TabId) => void;
}

const tabs: { id: TabId; label: string }[] = [
  { id: "library", label: "Library" },
  { id: "perform", label: "Perform" },
];

export const Tabs: Component<TabsProps> = (props) => {
  return (
    <div class={styles.tabs}>
      <For each={tabs}>
        {(tab) => (
          <button
            class={styles.tab}
            classList={{ [styles.active]: props.activeTab === tab.id }}
            onClick={() => props.onTabChange(tab.id)}
          >
            {tab.label}
          </button>
        )}
      </For>
    </div>
  );
};
