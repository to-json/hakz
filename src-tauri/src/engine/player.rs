use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use parking_lot::RwLock;
use rtrb::Producer;

use super::params::AtomicParams;

/// Grain audio player with crossfading
pub struct GrainPlayer {
    grains: Arc<RwLock<Vec<Vec<f32>>>>,
    params: Arc<AtomicParams>,
    current_grain_id: AtomicU32,
    next_grain_id: AtomicU32,
    position: AtomicU32,
    crossfade_position: AtomicU32,
    crossfade_samples: AtomicU32,
    is_crossfading: AtomicBool,
    sample_rate: u32,
}

impl GrainPlayer {
    pub fn new(params: Arc<AtomicParams>, sample_rate: u32) -> Self {
        let crossfade_ms = params.crossfade_ms();
        let crossfade_samples = (sample_rate as f32 * crossfade_ms / 1000.0) as u32;
        Self {
            grains: Arc::new(RwLock::new(Vec::new())),
            params,
            current_grain_id: AtomicU32::new(u32::MAX),
            next_grain_id: AtomicU32::new(u32::MAX),
            position: AtomicU32::new(0),
            crossfade_position: AtomicU32::new(0),
            crossfade_samples: AtomicU32::new(crossfade_samples),
            is_crossfading: AtomicBool::new(false),
            sample_rate,
        }
    }

    /// Load grain audio data
    pub fn load_grains(&self, grains: Vec<Vec<f32>>) {
        let mut data = self.grains.write();
        *data = grains;
    }

    /// Set next grain to play
    pub fn set_grain(&self, grain_id: u32) {
        let current = self.current_grain_id.load(Ordering::Relaxed);
        if grain_id != current {
            self.next_grain_id.store(grain_id, Ordering::Relaxed);
            if current != u32::MAX {
                // Update crossfade duration from params
                let crossfade_ms = self.params.crossfade_ms();
                let cf_samples = (self.sample_rate as f32 * crossfade_ms / 1000.0) as u32;
                self.crossfade_samples.store(cf_samples.max(1), Ordering::Relaxed);

                self.is_crossfading.store(true, Ordering::Relaxed);
                self.crossfade_position.store(0, Ordering::Relaxed);
            } else {
                // First grain, switch immediately
                self.current_grain_id.store(grain_id, Ordering::Relaxed);
                self.position.store(0, Ordering::Relaxed);
            }
        }
    }

    /// Fill output buffer with audio
    pub fn fill_buffer(&self, output: &mut [f32]) {
        let grains = self.grains.read();
        let output_gain = self.params.output_gain();

        for sample in output.iter_mut() {
            *sample = self.next_sample(&grains) * output_gain;
        }
    }

    fn next_sample(&self, grains: &[Vec<f32>]) -> f32 {
        let current_id = self.current_grain_id.load(Ordering::Relaxed);
        if current_id == u32::MAX || current_id as usize >= grains.len() {
            return 0.0;
        }

        let current_grain = &grains[current_id as usize];
        if current_grain.is_empty() {
            return 0.0;
        }

        let pos = self.position.load(Ordering::Relaxed) as usize;
        let current_sample = current_grain.get(pos % current_grain.len()).copied().unwrap_or(0.0);

        // Handle crossfading
        if self.is_crossfading.load(Ordering::Relaxed) {
            let next_id = self.next_grain_id.load(Ordering::Relaxed);
            if next_id != u32::MAX && (next_id as usize) < grains.len() {
                let next_grain = &grains[next_id as usize];
                let cf_pos = self.crossfade_position.load(Ordering::Relaxed);
                let cf_samples = self.crossfade_samples.load(Ordering::Relaxed);

                if cf_pos < cf_samples && !next_grain.is_empty() {
                    let fade_out = 1.0 - (cf_pos as f32 / cf_samples as f32);
                    let fade_in = cf_pos as f32 / cf_samples as f32;
                    let next_sample = next_grain.get(cf_pos as usize % next_grain.len()).copied().unwrap_or(0.0);

                    self.crossfade_position.fetch_add(1, Ordering::Relaxed);
                    self.position.fetch_add(1, Ordering::Relaxed);

                    return current_sample * fade_out + next_sample * fade_in;
                } else {
                    // Crossfade complete
                    self.is_crossfading.store(false, Ordering::Relaxed);
                    self.current_grain_id.store(next_id, Ordering::Relaxed);
                    self.position.store(cf_pos, Ordering::Relaxed);
                }
            }
        }

        // Advance position, looping within grain
        let new_pos = (pos + 1) % current_grain.len();
        self.position.store(new_pos as u32, Ordering::Relaxed);

        current_sample
    }

    /// Reset player state
    pub fn reset(&self) {
        self.current_grain_id.store(u32::MAX, Ordering::Relaxed);
        self.next_grain_id.store(u32::MAX, Ordering::Relaxed);
        self.position.store(0, Ordering::Relaxed);
        self.crossfade_position.store(0, Ordering::Relaxed);
        self.is_crossfading.store(false, Ordering::Relaxed);
    }
}

/// Engine that combines matcher and player
pub struct Engine {
    pub player: Arc<GrainPlayer>,
    pub params: Arc<AtomicParams>,
    running: AtomicBool,
}

impl Engine {
    pub fn new(sample_rate: u32) -> Self {
        let params = Arc::new(AtomicParams::new());
        let player = Arc::new(GrainPlayer::new(params.clone(), sample_rate));

        Self {
            player,
            params,
            running: AtomicBool::new(false),
        }
    }

    pub fn start(&self) {
        self.running.store(true, Ordering::SeqCst);
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        self.player.reset();
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn set_grain(&self, grain_id: u32) {
        if self.is_running() {
            self.player.set_grain(grain_id);
        }
    }
}
