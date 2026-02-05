import { Component, For } from "solid-js";
import styles from "./DevicePicker.module.css";

interface DeviceInfo {
  id: string;
  name: string;
  is_input: boolean;
  is_default: boolean;
}

interface DevicePickerProps {
  label: string;
  devices: DeviceInfo[];
  value: string;
  onChange: (id: string) => void;
}

export const DevicePicker: Component<DevicePickerProps> = (props) => {
  return (
    <div class={styles.container}>
      <label class={styles.label}>{props.label}</label>
      <select
        class={styles.select}
        value={props.value}
        onChange={(e) => props.onChange(e.target.value)}
      >
        <option value="default">System Default</option>
        <For each={props.devices}>
          {(device) => (
            <option value={device.id}>
              {device.name}
              {device.is_default ? " (Default)" : ""}
            </option>
          )}
        </For>
      </select>
    </div>
  );
};
