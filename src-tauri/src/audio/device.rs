use cpal::traits::{DeviceTrait, HostTrait};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DeviceError {
    #[error("No audio host available")]
    NoHost,
    #[error("Device not found: {0}")]
    NotFound(String),
    #[error("Failed to get device name")]
    NameError,
    #[error("No default input device")]
    NoDefaultInput,
    #[error("No default output device")]
    NoDefaultOutput,
    #[error("cpal error: {0}")]
    Cpal(#[from] cpal::DevicesError),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub is_input: bool,
    pub is_default: bool,
}

pub fn enumerate_devices() -> Result<Vec<DeviceInfo>, DeviceError> {
    let host = cpal::default_host();
    let mut devices = Vec::new();

    let default_input_name = host
        .default_input_device()
        .and_then(|d| d.description().ok().map(|desc| desc.name().to_string()));
    let default_output_name = host
        .default_output_device()
        .and_then(|d| d.description().ok().map(|desc| desc.name().to_string()));

    // Input devices
    for (idx, device) in host.input_devices()?.enumerate() {
        if let Ok(name) = device.description().map(|d| d.name().to_string()) {
            let is_default = default_input_name.as_ref() == Some(&name);
            devices.push(DeviceInfo {
                id: format!("input_{}", idx),
                name: name.clone(),
                is_input: true,
                is_default,
            });
        }
    }

    // Output devices
    for (idx, device) in host.output_devices()?.enumerate() {
        if let Ok(name) = device.description().map(|d| d.name().to_string()) {
            let is_default = default_output_name.as_ref() == Some(&name);
            devices.push(DeviceInfo {
                id: format!("output_{}", idx),
                name: name.clone(),
                is_input: false,
                is_default,
            });
        }
    }

    Ok(devices)
}

pub fn get_input_device(id: &str) -> Result<cpal::Device, DeviceError> {
    let host = cpal::default_host();

    if id == "default" {
        return host.default_input_device().ok_or(DeviceError::NoDefaultInput);
    }

    let idx: usize = id
        .strip_prefix("input_")
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| DeviceError::NotFound(id.to_string()))?;

    host.input_devices()?
        .nth(idx)
        .ok_or_else(|| DeviceError::NotFound(id.to_string()))
}

pub fn get_output_device(id: &str) -> Result<cpal::Device, DeviceError> {
    let host = cpal::default_host();

    if id == "default" {
        return host.default_output_device().ok_or(DeviceError::NoDefaultOutput);
    }

    let idx: usize = id
        .strip_prefix("output_")
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| DeviceError::NotFound(id.to_string()))?;

    host.output_devices()?
        .nth(idx)
        .ok_or_else(|| DeviceError::NotFound(id.to_string()))
}
