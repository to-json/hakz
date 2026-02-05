import { useEngineStore } from "../stores/engine";
import { useUiStore } from "../stores/ui";

export function setupKeyboardShortcuts() {
  const engine = useEngineStore();
  const ui = useUiStore();

  const handleKeyDown = (e: KeyboardEvent) => {
    // Ignore if in an input field
    if (
      e.target instanceof HTMLInputElement ||
      e.target instanceof HTMLTextAreaElement ||
      e.target instanceof HTMLSelectElement
    ) {
      return;
    }

    switch (e.key) {
      case " ": // Space - start/stop
        e.preventDefault();
        if (engine.isRunning()) {
          engine.stop();
        } else {
          engine.start();
        }
        break;

      case "Tab": // Tab - switch tabs
        if (!e.ctrlKey && !e.metaKey && !e.altKey) {
          e.preventDefault();
          ui.cycleTab();
        }
        break;

      case "f": // F - fullscreen/pop-out
      case "F":
        if (!e.metaKey && !e.ctrlKey) {
          e.preventDefault();
          engine.popOutVideo();
        }
        break;

      case "1": // View modes
        e.preventDefault();
        ui.setViewMode("full");
        break;

      case "2":
        e.preventDefault();
        ui.setViewMode("minimal");
        break;

      case "3":
        e.preventDefault();
        ui.setViewMode("video");
        break;

      case ",": // Cmd+, - settings
        if (e.metaKey || e.ctrlKey) {
          e.preventDefault();
          ui.toggleSettings();
        }
        break;

      case "Escape": // Escape - close modals
        if (ui.settingsOpen()) {
          ui.setSettingsOpen(false);
        }
        break;
    }
  };

  window.addEventListener("keydown", handleKeyDown);

  return () => {
    window.removeEventListener("keydown", handleKeyDown);
  };
}
