use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};

/// Atomic engine parameters for real-time control
pub struct AtomicParams {
    input_gain: AtomicU32,
    output_gain: AtomicU32,
    continuity_weight: AtomicU32,
    match_threshold: AtomicU32,
    k_neighbors: AtomicU32,
    // New grain timing params
    min_hold_ms: AtomicU32,
    crossfade_ms: AtomicU32,
    min_rms: AtomicU32,
}

impl AtomicParams {
    pub fn new() -> Self {
        Self {
            input_gain: AtomicU32::new(f32_to_u32(1.0)),
            output_gain: AtomicU32::new(f32_to_u32(1.0)),
            continuity_weight: AtomicU32::new(f32_to_u32(0.5)),
            match_threshold: AtomicU32::new(f32_to_u32(0.1)),
            k_neighbors: AtomicU32::new(5),
            min_hold_ms: AtomicU32::new(f32_to_u32(100.0)),  // 100ms default
            crossfade_ms: AtomicU32::new(f32_to_u32(20.0)),  // 20ms default
            min_rms: AtomicU32::new(f32_to_u32(0.01)),
        }
    }

    pub fn input_gain(&self) -> f32 {
        u32_to_f32(self.input_gain.load(Ordering::Relaxed))
    }

    pub fn set_input_gain(&self, value: f32) {
        self.input_gain.store(f32_to_u32(value), Ordering::Relaxed);
    }

    pub fn output_gain(&self) -> f32 {
        u32_to_f32(self.output_gain.load(Ordering::Relaxed))
    }

    pub fn set_output_gain(&self, value: f32) {
        self.output_gain.store(f32_to_u32(value), Ordering::Relaxed);
    }

    pub fn continuity_weight(&self) -> f32 {
        u32_to_f32(self.continuity_weight.load(Ordering::Relaxed))
    }

    pub fn set_continuity_weight(&self, value: f32) {
        self.continuity_weight
            .store(f32_to_u32(value), Ordering::Relaxed);
    }

    pub fn match_threshold(&self) -> f32 {
        u32_to_f32(self.match_threshold.load(Ordering::Relaxed))
    }

    pub fn set_match_threshold(&self, value: f32) {
        self.match_threshold
            .store(f32_to_u32(value), Ordering::Relaxed);
    }

    pub fn k_neighbors(&self) -> usize {
        self.k_neighbors.load(Ordering::Relaxed) as usize
    }

    pub fn set_k_neighbors(&self, value: usize) {
        self.k_neighbors.store(value as u32, Ordering::Relaxed);
    }

    pub fn min_hold_ms(&self) -> f32 {
        u32_to_f32(self.min_hold_ms.load(Ordering::Relaxed))
    }

    pub fn set_min_hold_ms(&self, value: f32) {
        self.min_hold_ms.store(f32_to_u32(value), Ordering::Relaxed);
    }

    pub fn crossfade_ms(&self) -> f32 {
        u32_to_f32(self.crossfade_ms.load(Ordering::Relaxed))
    }

    pub fn set_crossfade_ms(&self, value: f32) {
        self.crossfade_ms.store(f32_to_u32(value), Ordering::Relaxed);
    }

    pub fn min_rms(&self) -> f32 {
        u32_to_f32(self.min_rms.load(Ordering::Relaxed))
    }

    pub fn set_min_rms(&self, value: f32) {
        self.min_rms.store(f32_to_u32(value), Ordering::Relaxed);
    }
}

impl Default for AtomicParams {
    fn default() -> Self {
        Self::new()
    }
}

/// Convert f32 to u32 for atomic storage
fn f32_to_u32(f: f32) -> u32 {
    f.to_bits()
}

/// Convert u32 back to f32
fn u32_to_f32(u: u32) -> f32 {
    f32::from_bits(u)
}

/// Serializable parameters for settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineParams {
    pub input_gain: f32,
    pub output_gain: f32,
    pub continuity_weight: f32,
    pub match_threshold: f32,
    pub k_neighbors: usize,
    pub min_hold_ms: f32,
    pub crossfade_ms: f32,
    pub min_rms: f32,
}

impl EngineParams {
    pub fn new() -> Self {
        Self {
            input_gain: 1.0,
            output_gain: 1.0,
            continuity_weight: 0.5,
            match_threshold: 0.1,
            k_neighbors: 5,
            min_hold_ms: 100.0,
            crossfade_ms: 20.0,
            min_rms: 0.01,
        }
    }

    pub fn apply_to(&self, atomic: &AtomicParams) {
        atomic.set_input_gain(self.input_gain);
        atomic.set_output_gain(self.output_gain);
        atomic.set_continuity_weight(self.continuity_weight);
        atomic.set_match_threshold(self.match_threshold);
        atomic.set_k_neighbors(self.k_neighbors);
        atomic.set_min_hold_ms(self.min_hold_ms);
        atomic.set_crossfade_ms(self.crossfade_ms);
        atomic.set_min_rms(self.min_rms);
    }

    pub fn from_atomic(atomic: &AtomicParams) -> Self {
        Self {
            input_gain: atomic.input_gain(),
            output_gain: atomic.output_gain(),
            continuity_weight: atomic.continuity_weight(),
            match_threshold: atomic.match_threshold(),
            k_neighbors: atomic.k_neighbors(),
            min_hold_ms: atomic.min_hold_ms(),
            crossfade_ms: atomic.crossfade_ms(),
            min_rms: atomic.min_rms(),
        }
    }
}

impl Default for EngineParams {
    fn default() -> Self {
        Self::new()
    }
}

/// Analysis preset configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisPreset {
    pub name: String,
    pub fft_size: usize,
    pub hop_size: usize,
    pub onset_threshold: f32,
    pub min_grain_ms: f32,
    pub max_grain_ms: f32,
}

impl AnalysisPreset {
    pub fn rhythmic() -> Self {
        Self {
            name: "Rhythmic".to_string(),
            fft_size: 1024,
            hop_size: 256,
            onset_threshold: 0.3,
            min_grain_ms: 50.0,
            max_grain_ms: 500.0,
        }
    }

    pub fn textural() -> Self {
        Self {
            name: "Textural".to_string(),
            fft_size: 4096,
            hop_size: 1024,
            onset_threshold: 0.1,
            min_grain_ms: 100.0,
            max_grain_ms: 2000.0,
        }
    }

    pub fn speech() -> Self {
        Self {
            name: "Speech".to_string(),
            fft_size: 2048,
            hop_size: 512,
            onset_threshold: 0.2,
            min_grain_ms: 80.0,
            max_grain_ms: 800.0,
        }
    }

    pub fn default_preset() -> Self {
        Self {
            name: "Default".to_string(),
            fft_size: 2048,
            hop_size: 256,
            onset_threshold: 0.2,
            min_grain_ms: 50.0,
            max_grain_ms: 1000.0,
        }
    }
}
