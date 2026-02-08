use rtrb::{Consumer, Producer};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tracing::{debug, info};

use super::matcher::RealtimeMatcher;
use super::player::GrainPlayer;

/// Event payload for grain match events
#[derive(Debug, Clone, Serialize)]
pub struct GrainMatchEvent {
    pub grain_id: u32,
    pub distance: f32,
    pub timestamp_ms: f64,
    pub source_index: usize,
}

/// Event payload for waveform display
#[derive(Debug, Clone, Serialize)]
pub struct WaveformEvent {
    pub samples: Vec<f32>,
}

/// Audio processor that runs on a dedicated thread
pub struct AudioProcessor {
    input_consumer: Consumer<f32>,
    output_producer: Producer<f32>,
    matcher: RealtimeMatcher,
    player: Arc<GrainPlayer>,
    app_handle: AppHandle,
    grain_timestamps: Arc<Vec<f64>>,
    grain_source_indices: Arc<Vec<usize>>,
    running: Arc<AtomicBool>,
    // Event throttling
    last_match_event: Instant,
    last_waveform_event: Instant,
    waveform_buffer: Vec<f32>,
    current_grain_id: Option<u32>,
}

impl AudioProcessor {
    pub fn new(
        input_consumer: Consumer<f32>,
        output_producer: Producer<f32>,
        matcher: RealtimeMatcher,
        player: Arc<GrainPlayer>,
        app_handle: AppHandle,
        grain_timestamps: Vec<f64>,
        grain_source_indices: Vec<usize>,
        running: Arc<AtomicBool>,
    ) -> Self {
        Self {
            input_consumer,
            output_producer,
            matcher,
            player,
            app_handle,
            grain_timestamps: Arc::new(grain_timestamps),
            grain_source_indices: Arc::new(grain_source_indices),
            running,
            last_match_event: Instant::now(),
            last_waveform_event: Instant::now(),
            waveform_buffer: Vec::with_capacity(4096),
            current_grain_id: None,
        }
    }

    /// Run the processing loop (call this in a dedicated thread)
    pub fn run(&mut self) {
        info!("Audio processor started");

        let mut input_buffer = [0.0f32; 256];
        let mut output_buffer = [0.0f32; 256];

        // Throttle intervals
        let match_event_interval = Duration::from_millis(33); // ~30Hz
        let waveform_event_interval = Duration::from_millis(33); // ~30Hz

        while self.running.load(Ordering::SeqCst) {
            // Read available input samples
            let samples_read = self.read_input(&mut input_buffer);

            if samples_read > 0 {
                let input_samples = &input_buffer[..samples_read];

                // Accumulate samples for waveform display
                self.waveform_buffer.extend_from_slice(input_samples);

                // Process through matcher
                if let Some(match_result) = self.matcher.process(input_samples) {
                    if match_result.muted {
                        // Input below volume gate — silence the output
                        if self.current_grain_id.is_some() {
                            self.player.reset();
                            self.current_grain_id = None;
                        }
                    } else {
                        // Update player grain on match change
                        if match_result.changed {
                            self.player.set_grain(match_result.grain_id);
                            self.current_grain_id = Some(match_result.grain_id);
                        }

                        // Emit match event (throttled)
                        let now = Instant::now();
                        if now.duration_since(self.last_match_event) >= match_event_interval {
                            self.emit_match_event(match_result.grain_id, match_result.distance);
                            self.last_match_event = now;
                        }
                    }
                }

                // Generate output from player
                self.player.fill_buffer(&mut output_buffer[..samples_read]);

                // Write to output ring buffer
                self.write_output(&output_buffer[..samples_read]);

                // Emit waveform event (throttled)
                let now = Instant::now();
                if now.duration_since(self.last_waveform_event) >= waveform_event_interval
                    && !self.waveform_buffer.is_empty()
                {
                    self.emit_waveform_event();
                    self.last_waveform_event = now;
                }
            } else {
                // No input available, sleep briefly to avoid spinning
                std::thread::sleep(Duration::from_micros(100));
            }
        }

        info!("Audio processor stopped");
    }

    fn read_input(&mut self, buffer: &mut [f32]) -> usize {
        let mut count = 0;
        for sample in buffer.iter_mut() {
            match self.input_consumer.pop() {
                Ok(s) => {
                    *sample = s;
                    count += 1;
                }
                Err(_) => break,
            }
        }
        count
    }

    fn write_output(&mut self, samples: &[f32]) {
        for &sample in samples {
            // If buffer is full, drop the sample (underrun handling)
            let _ = self.output_producer.push(sample);
        }
    }

    fn emit_match_event(&self, grain_id: u32, distance: f32) {
        let timestamp_ms = self.grain_timestamps
            .get(grain_id as usize)
            .copied()
            .unwrap_or(0.0);
        let source_index = self.grain_source_indices
            .get(grain_id as usize)
            .copied()
            .unwrap_or(0);

        let event = GrainMatchEvent {
            grain_id,
            distance,
            timestamp_ms,
            source_index,
        };

        if let Err(e) = self.app_handle.emit("grain-match", &event) {
            debug!("Failed to emit grain-match event: {}", e);
        }
    }

    fn emit_waveform_event(&mut self) {
        // Downsample to ~128 samples for display
        let target_samples = 128;
        let downsampled = if self.waveform_buffer.len() > target_samples {
            let step = self.waveform_buffer.len() / target_samples;
            self.waveform_buffer
                .chunks(step)
                .map(|chunk| {
                    // Take max absolute value in chunk for better peak visualization
                    chunk.iter()
                        .map(|s| s.abs())
                        .max_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
                        .unwrap_or(0.0)
                })
                .take(target_samples)
                .collect()
        } else {
            self.waveform_buffer.iter().map(|s| s.abs()).collect()
        };

        let event = WaveformEvent { samples: downsampled };

        if let Err(e) = self.app_handle.emit("input-waveform", &event) {
            debug!("Failed to emit input-waveform event: {}", e);
        }

        self.waveform_buffer.clear();
    }
}
