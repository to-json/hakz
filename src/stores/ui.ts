import { createSignal } from "solid-js";

export type TabId = "library" | "perform";
export type ViewMode = "full" | "minimal" | "video";

const [activeTab, setActiveTab] = createSignal<TabId>("library");
const [viewMode, setViewMode] = createSignal<ViewMode>("full");
const [settingsOpen, setSettingsOpen] = createSignal(false);

export function useUiStore() {
  return {
    activeTab,
    setActiveTab,
    viewMode,
    setViewMode,
    settingsOpen,
    setSettingsOpen,
    toggleSettings: () => setSettingsOpen((prev) => !prev),
    cycleViewMode: () => {
      setViewMode((mode) => {
        switch (mode) {
          case "full":
            return "minimal";
          case "minimal":
            return "video";
          case "video":
            return "full";
        }
      });
    },
    cycleTab: () => {
      setActiveTab((tab) => (tab === "library" ? "perform" : "library"));
    },
  };
}
