use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{Device, SampleFormat, Stream};
use rtrb::{Consumer, Producer};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use thiserror::Error;
use tracing::{debug, error, info};

use super::device::{get_input_device, get_output_device, DeviceError};

#[derive(Debug, Error)]
pub enum StreamError {
    #[error("Device error: {0}")]
    Device(#[from] DeviceError),
    #[error("No supported config")]
    NoSupportedConfig,
    #[error("Build stream error: {0}")]
    BuildStream(#[from] cpal::BuildStreamError),
    #[error("Play stream error: {0}")]
    PlayStream(#[from] cpal::PlayStreamError),
    #[error("Pause stream error: {0}")]
    PauseStream(#[from] cpal::PauseStreamError),
    #[error("Supported configs error: {0}")]
    SupportedConfigs(#[from] cpal::SupportedStreamConfigsError),
    #[error("Audio thread error")]
    ThreadError,
}

enum AudioCommand {
    Start {
        input_id: String,
        output_id: String,
        producer: Producer<f32>,
        consumer: Consumer<f32>,
        target_sample_rate: u32,
    },
    StartOutputOnly {
        output_id: String,
        consumer: Consumer<f32>,
        sample_rate: u32,
    },
    Stop,
    Shutdown,
}

/// Audio manager that runs streams on a dedicated thread
pub struct AudioManager {
    cmd_tx: Sender<AudioCommand>,
    thread_handle: Option<JoinHandle<()>>,
    running: Arc<AtomicBool>,
    sample_rate: Arc<AtomicU32>,
}

impl AudioManager {
    pub fn new() -> Self {
        let (cmd_tx, cmd_rx) = channel();
        let running = Arc::new(AtomicBool::new(false));
        let sample_rate = Arc::new(AtomicU32::new(44100));

        let running_clone = running.clone();
        let sample_rate_clone = sample_rate.clone();

        let thread_handle = thread::spawn(move || {
            audio_thread(cmd_rx, running_clone, sample_rate_clone);
        });

        Self {
            cmd_tx,
            thread_handle: Some(thread_handle),
            running,
            sample_rate,
        }
    }

    pub fn start(
        &self,
        input_id: String,
        output_id: String,
        producer: Producer<f32>,
        consumer: Consumer<f32>,
        target_sample_rate: u32,
    ) -> Result<(), StreamError> {
        self.cmd_tx
            .send(AudioCommand::Start {
                input_id,
                output_id,
                producer,
                consumer,
                target_sample_rate,
            })
            .map_err(|_| StreamError::ThreadError)
    }

    pub fn start_output_only(
        &self,
        output_id: String,
        consumer: Consumer<f32>,
        sample_rate: u32,
    ) -> Result<(), StreamError> {
        self.cmd_tx
            .send(AudioCommand::StartOutputOnly {
                output_id,
                consumer,
                sample_rate,
            })
            .map_err(|_| StreamError::ThreadError)
    }

    pub fn stop(&self) {
        let _ = self.cmd_tx.send(AudioCommand::Stop);
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate.load(Ordering::SeqCst)
    }
}

impl Drop for AudioManager {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(AudioCommand::Shutdown);
        if let Some(handle) = self.thread_handle.take() {
            let _ = handle.join();
        }
    }
}

impl Default for AudioManager {
    fn default() -> Self {
        Self::new()
    }
}

fn audio_thread(
    cmd_rx: Receiver<AudioCommand>,
    running: Arc<AtomicBool>,
    sample_rate: Arc<AtomicU32>,
) {
    let mut input_stream: Option<Stream> = None;
    let mut output_stream: Option<Stream> = None;

    loop {
        match cmd_rx.recv() {
            Ok(AudioCommand::Start {
                input_id,
                output_id,
                producer,
                consumer,
                target_sample_rate,
            }) => {
                // Stop existing streams
                input_stream.take();
                output_stream.take();

                match start_streams(&input_id, &output_id, producer, consumer, target_sample_rate, &sample_rate) {
                    Ok((input, output)) => {
                        input_stream = Some(input);
                        output_stream = Some(output);
                        running.store(true, Ordering::SeqCst);
                        info!("Audio streams started");
                    }
                    Err(e) => {
                        error!("Failed to start audio: {}", e);
                    }
                }
            }
            Ok(AudioCommand::StartOutputOnly {
                output_id,
                consumer,
                sample_rate: sr,
            }) => {
                // Stop existing streams
                input_stream.take();
                output_stream.take();

                match start_output_stream(&output_id, consumer, sr, &sample_rate) {
                    Ok(output) => {
                        output_stream = Some(output);
                        running.store(true, Ordering::SeqCst);
                        info!("Output-only audio stream started");
                    }
                    Err(e) => {
                        error!("Failed to start output audio: {}", e);
                    }
                }
            }
            Ok(AudioCommand::Stop) => {
                input_stream.take();
                output_stream.take();
                running.store(false, Ordering::SeqCst);
                debug!("Audio streams stopped");
            }
            Ok(AudioCommand::Shutdown) => {
                input_stream.take();
                output_stream.take();
                running.store(false, Ordering::SeqCst);
                debug!("Audio thread shutting down");
                break;
            }
            Err(_) => {
                // Channel closed, exit
                break;
            }
        }
    }
}

fn start_streams(
    input_id: &str,
    output_id: &str,
    mut producer: Producer<f32>,
    mut consumer: Consumer<f32>,
    target_sample_rate: u32,
    sample_rate_out: &Arc<AtomicU32>,
) -> Result<(Stream, Stream), StreamError> {
    let input_device = get_input_device(input_id)?;
    let output_device = get_output_device(output_id)?;

    let input_config = get_preferred_config(&input_device, true)?;
    let output_config = get_preferred_config(&output_device, false)?;

    let device_sr = input_config.sample_rate().0;
    sample_rate_out.store(target_sample_rate, Ordering::SeqCst);
    let channels = input_config.channels() as usize;

    // Decimation ratio from device rate to target rate
    let ratio = device_sr as f64 / target_sample_rate as f64;

    info!(
        "Starting audio: device {} Hz -> target {} Hz (ratio {:.3}), {} ch",
        device_sr, target_sample_rate, ratio, channels
    );

    // Input stream — downsample to target_sample_rate via accumulator
    let mut accum = 0.0f64;
    let input_stream = input_device.build_input_stream(
        &input_config.into(),
        move |data: &[f32], _: &cpal::InputCallbackInfo| {
            if channels >= 2 {
                for chunk in data.chunks(channels) {
                    let mono = (chunk[0] + chunk.get(1).copied().unwrap_or(0.0)) * 0.5;
                    accum += 1.0;
                    if accum >= ratio {
                        accum -= ratio;
                        let _ = producer.push(mono);
                    }
                }
            } else {
                for &sample in data {
                    accum += 1.0;
                    if accum >= ratio {
                        accum -= ratio;
                        let _ = producer.push(sample);
                    }
                }
            }
        },
        |err| error!("Input stream error: {}", err),
        None,
    )?;

    // Output stream at target sample rate
    let output_channels = output_config.channels() as usize;
    let out_config = cpal::StreamConfig {
        channels: output_config.channels(),
        sample_rate: cpal::SampleRate(target_sample_rate),
        buffer_size: cpal::BufferSize::Default,
    };
    let output_stream = output_device.build_output_stream(
        &out_config,
        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
            for frame in data.chunks_mut(output_channels) {
                let sample = consumer.pop().unwrap_or(0.0);
                for ch in frame.iter_mut() {
                    *ch = sample;
                }
            }
        },
        |err| error!("Output stream error: {}", err),
        None,
    )?;

    input_stream.play()?;
    output_stream.play()?;

    Ok((input_stream, output_stream))
}

fn start_output_stream(
    output_id: &str,
    mut consumer: Consumer<f32>,
    sr: u32,
    sample_rate_out: &Arc<AtomicU32>,
) -> Result<Stream, StreamError> {
    let output_device = get_output_device(output_id)?;
    let output_config = get_preferred_config(&output_device, false)?;

    sample_rate_out.store(sr, Ordering::SeqCst);
    let output_channels = output_config.channels() as usize;

    // Override the config sample rate to match our file's rate
    let config = cpal::StreamConfig {
        channels: output_config.channels(),
        sample_rate: cpal::SampleRate(sr),
        buffer_size: cpal::BufferSize::Default,
    };

    info!(
        "Starting output-only stream: {} Hz, {} channels",
        sr, output_channels
    );

    let output_stream = output_device.build_output_stream(
        &config,
        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
            for frame in data.chunks_mut(output_channels) {
                let sample = consumer.pop().unwrap_or(0.0);
                for ch in frame.iter_mut() {
                    *ch = sample;
                }
            }
        },
        |err| error!("Output stream error: {}", err),
        None,
    )?;

    output_stream.play()?;
    Ok(output_stream)
}

fn get_preferred_config(
    device: &Device,
    is_input: bool,
) -> Result<cpal::SupportedStreamConfig, StreamError> {
    let configs: Vec<_> = if is_input {
        device.supported_input_configs()?.collect()
    } else {
        device.supported_output_configs()?.collect()
    };

    let preferred_rates = [44100, 48000, 96000];

    for rate in preferred_rates {
        for config in &configs {
            if config.sample_format() == SampleFormat::F32
                && config.min_sample_rate().0 <= rate
                && config.max_sample_rate().0 >= rate
            {
                return Ok(config.clone().with_sample_rate(cpal::SampleRate(rate)));
            }
        }
    }

    for config in &configs {
        if config.sample_format() == SampleFormat::F32 {
            let rate = config
                .min_sample_rate()
                .0
                .max(44100)
                .min(config.max_sample_rate().0);
            return Ok(config.clone().with_sample_rate(cpal::SampleRate(rate)));
        }
    }

    configs
        .into_iter()
        .next()
        .map(|c| c.with_max_sample_rate())
        .ok_or(StreamError::NoSupportedConfig)
}
