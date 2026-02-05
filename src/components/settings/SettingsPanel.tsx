import { Component, createResource, createSignal } from "solid-js";
import { DevicePicker } from "./DevicePicker";
import { invoke } from "@tauri-apps/api/core";
import { useEngineStore } from "../../stores/engine";
import styles from "./SettingsPanel.module.css";

interface SettingsPanelProps {
  onClose: () => void;
}

interface DeviceInfo {
  id: string;
  name: string;
  is_input: boolean;
  is_default: boolean;
}

export const SettingsPanel: Component<SettingsPanelProps> = (props) => {
  const engine = useEngineStore();

  const [devices] = createResource(async () => {
    try {
      return await invoke<DeviceInfo[]>("get_audio_devices");
    } catch (e) {
      console.error("Failed to get audio devices:", e);
      return [];
    }
  });

  const [inputDevice, setInputDevice] = createSignal(engine.inputDevice());
  const [outputDevice, setOutputDevice] = createSignal(engine.outputDevice());

  const inputDevices = () => devices()?.filter((d) => d.is_input) ?? [];
  const outputDevices = () => devices()?.filter((d) => !d.is_input) ?? [];

  const handleApply = async () => {
    // Update engine store with selected devices
    engine.setDevices(inputDevice(), outputDevice());
    props.onClose();
  };

  return (
    <div class={styles.overlay} onClick={props.onClose}>
      <div class={styles.panel} onClick={(e) => e.stopPropagation()}>
        <div class={styles.header}>
          <h3 class={styles.title}>Settings</h3>
          <button class={styles.closeButton} onClick={props.onClose}>
            ×
          </button>
        </div>

        <div class={styles.content}>
          <section class={styles.section}>
            <h4 class={styles.sectionTitle}>Audio Devices</h4>

            <DevicePicker
              label="Input Device"
              devices={inputDevices()}
              value={inputDevice()}
              onChange={setInputDevice}
            />

            <DevicePicker
              label="Output Device"
              devices={outputDevices()}
              value={outputDevice()}
              onChange={setOutputDevice}
            />
          </section>

          <section class={styles.section}>
            <h4 class={styles.sectionTitle}>Keyboard Shortcuts</h4>
            <div class={styles.shortcuts}>
              <div class={styles.shortcut}>
                <span class={styles.key}>Space</span>
                <span class={styles.action}>Start/Stop</span>
              </div>
              <div class={styles.shortcut}>
                <span class={styles.key}>Tab</span>
                <span class={styles.action}>Switch tabs</span>
              </div>
              <div class={styles.shortcut}>
                <span class={styles.key}>F</span>
                <span class={styles.action}>Fullscreen/Pop-out</span>
              </div>
              <div class={styles.shortcut}>
                <span class={styles.key}>1/2/3</span>
                <span class={styles.action}>Cycle views</span>
              </div>
              <div class={styles.shortcut}>
                <span class={styles.key}>⌘,</span>
                <span class={styles.action}>Settings</span>
              </div>
            </div>
          </section>
        </div>

        <div class={styles.footer}>
          <button class={styles.cancelButton} onClick={props.onClose}>
            Cancel
          </button>
          <button class={styles.applyButton} onClick={handleApply}>
            Apply
          </button>
        </div>
      </div>
    </div>
  );
};
