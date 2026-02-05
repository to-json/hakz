import { Component, createSignal, Show } from "solid-js";
import { Tabs } from "./components/Tabs";
import { LibraryTab } from "./components/library/LibraryTab";
import { PerformTab } from "./components/perform/PerformTab";
import { SettingsPanel } from "./components/settings/SettingsPanel";
import styles from "./App.module.css";

export type TabId = "library" | "perform";

const App: Component = () => {
  const [activeTab, setActiveTab] = createSignal<TabId>("library");
  const [settingsOpen, setSettingsOpen] = createSignal(false);

  const handleKeyDown = (e: KeyboardEvent) => {
    // Tab: switch tabs
    if (e.key === "Tab" && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault();
      setActiveTab((prev) => (prev === "library" ? "perform" : "library"));
    }

    // Comma: open settings
    if (e.key === "," && (e.metaKey || e.ctrlKey)) {
      e.preventDefault();
      setSettingsOpen((prev) => !prev);
    }
  };

  // Register keyboard listener
  if (typeof window !== "undefined") {
    window.addEventListener("keydown", handleKeyDown);
  }

  return (
    <div class={styles.app}>
      <header class={styles.header}>
        <div class={styles.logo}>HaKZ</div>
        <Tabs activeTab={activeTab()} onTabChange={setActiveTab} />
        <button
          class={styles.settingsButton}
          onClick={() => setSettingsOpen((prev) => !prev)}
          title="Settings (Cmd+,)"
        >
          <SettingsIcon />
        </button>
      </header>

      <main class={styles.main}>
        <Show when={activeTab() === "library"}>
          <LibraryTab />
        </Show>
        <Show when={activeTab() === "perform"}>
          <PerformTab />
        </Show>
      </main>

      <Show when={settingsOpen()}>
        <SettingsPanel onClose={() => setSettingsOpen(false)} />
      </Show>
    </div>
  );
};

const SettingsIcon: Component = () => (
  <svg
    width="16"
    height="16"
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    stroke-width="1.5"
  >
    <circle cx="8" cy="8" r="2" />
    <path d="M8 1v2M8 13v2M1 8h2M13 8h2M2.93 2.93l1.41 1.41M11.66 11.66l1.41 1.41M2.93 13.07l1.41-1.41M11.66 4.34l1.41-1.41" />
  </svg>
);

export default App;
