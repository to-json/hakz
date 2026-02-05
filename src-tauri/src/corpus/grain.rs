use serde::{Deserialize, Serialize};

/// Grain with full metadata for corpus
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorpusGrain {
    pub id: u32,
    pub start_sample: usize,
    pub duration_samples: usize,
    pub timestamp_ms: f64,
    pub duration_ms: f64,
    pub features: [f32; 16],
    pub audio_data: Vec<f32>,
    pub thumbnail_data: Option<String>, // Base64 encoded thumbnail
}

impl CorpusGrain {
    pub fn new(id: u32, start_sample: usize, duration_samples: usize, sample_rate: u32) -> Self {
        let sample_rate_f = sample_rate as f64;
        Self {
            id,
            start_sample,
            duration_samples,
            timestamp_ms: (start_sample as f64 / sample_rate_f) * 1000.0,
            duration_ms: (duration_samples as f64 / sample_rate_f) * 1000.0,
            features: [0.0; 16],
            audio_data: Vec::new(),
            thumbnail_data: None,
        }
    }
}

/// Compact grain info for serialization (without audio data)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrainInfo {
    pub id: u32,
    pub timestamp_ms: f64,
    pub duration_ms: f64,
    pub features: [f32; 16],
}

impl From<&CorpusGrain> for GrainInfo {
    fn from(grain: &CorpusGrain) -> Self {
        Self {
            id: grain.id,
            timestamp_ms: grain.timestamp_ms,
            duration_ms: grain.duration_ms,
            features: grain.features,
        }
    }
}

/// Complete corpus data
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Corpus {
    pub grains: Vec<CorpusGrain>,
    pub sample_rate: u32,
    pub video_path: String,
    pub video_width: u32,
    pub video_height: u32,
    pub video_duration_ms: f64,
}

impl Corpus {
    pub fn new(video_path: String, sample_rate: u32) -> Self {
        Self {
            grains: Vec::new(),
            sample_rate,
            video_path,
            video_width: 0,
            video_height: 0,
            video_duration_ms: 0.0,
        }
    }

    pub fn add_grain(&mut self, grain: CorpusGrain) {
        self.grains.push(grain);
    }

    pub fn get_grain(&self, id: u32) -> Option<&CorpusGrain> {
        self.grains.iter().find(|g| g.id == id)
    }

    pub fn grain_count(&self) -> usize {
        self.grains.len()
    }
}
