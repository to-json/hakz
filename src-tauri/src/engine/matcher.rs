use std::sync::Arc;
use std::time::Instant;

use crate::corpus::CorpusIndex;
use crate::dsp::{features, fft::FftProcessor, mfcc::MfccExtractor, FeatureVector};

use super::params::AtomicParams;

/// Real-time feature extractor and matcher
pub struct RealtimeMatcher {
    fft: FftProcessor,
    mfcc: MfccExtractor,
    index: Arc<CorpusIndex>,
    params: Arc<AtomicParams>,
    buffer: Vec<f32>,
    buffer_pos: usize,
    last_match: Option<u32>,
    last_match_distance: f32,
    last_match_time: Instant,
    prev_spectrum: Vec<f32>,
    sample_rate: u32,
}

impl RealtimeMatcher {
    pub fn new(
        index: Arc<CorpusIndex>,
        params: Arc<AtomicParams>,
        sample_rate: u32,
        fft_size: usize,
    ) -> Self {
        let spectrum_size = fft_size / 2 + 1;
        Self {
            fft: FftProcessor::new(fft_size),
            mfcc: MfccExtractor::new(sample_rate, fft_size, 26, 13),
            index,
            params,
            buffer: vec![0.0; fft_size],
            buffer_pos: 0,
            last_match: None,
            last_match_distance: f32::MAX,
            last_match_time: Instant::now(),
            prev_spectrum: vec![0.0; spectrum_size],
            sample_rate,
        }
    }

    /// Process input samples and return matched grain ID if changed
    pub fn process(&mut self, samples: &[f32]) -> Option<MatchResult> {
        let fft_size = self.fft.fft_size();
        let input_gain = self.params.input_gain();

        for &sample in samples {
            self.buffer[self.buffer_pos] = sample * input_gain;
            self.buffer_pos += 1;

            if self.buffer_pos >= fft_size {
                // Extract features
                let features = self.extract_features();

                // Volume gate: if input is too quiet, produce silence
                let min_rms = self.params.min_rms();
                if features.rms < min_rms {
                    self.last_match = None;
                    self.last_match_distance = f32::MAX;

                    // Shift buffer (overlap)
                    let hop_size = fft_size / 4;
                    self.buffer.copy_within(hop_size..fft_size, 0);
                    self.buffer_pos = fft_size - hop_size;

                    return Some(MatchResult {
                        grain_id: u32::MAX,
                        distance: f32::MAX,
                        changed: false,
                        muted: true,
                        features: features.to_array(),
                    });
                }

                // Query index
                let result = self.match_features(&features);

                // Shift buffer (overlap)
                let hop_size = fft_size / 4;
                self.buffer.copy_within(hop_size..fft_size, 0);
                self.buffer_pos = fft_size - hop_size;

                return result;
            }
        }

        None
    }

    fn extract_features(&mut self) -> FeatureVector {
        let mut features = FeatureVector::new();
        let spectrum_size = self.fft.spectrum_size();

        // Power spectrum for MFCC
        let mut power_spectrum = vec![0.0; spectrum_size];
        self.fft.power_spectrum(&self.buffer, &mut power_spectrum);

        // MFCCs
        self.mfcc.extract(&power_spectrum, &mut features.mfcc);

        // Magnitude spectrum for other features
        let mut magnitude_spectrum = vec![0.0; spectrum_size];
        for i in 0..spectrum_size {
            magnitude_spectrum[i] = power_spectrum[i].sqrt();
        }

        // Spectral centroid
        features.centroid =
            features::spectral_centroid(&magnitude_spectrum, self.sample_rate as f32, self.fft.fft_size());

        // RMS
        features.rms = features::rms(&self.buffer);

        // Zero crossing rate
        features.zcr = features::zero_crossing_rate(&self.buffer);

        // Update previous spectrum for next iteration
        self.prev_spectrum.copy_from_slice(&magnitude_spectrum);

        features
    }

    fn match_features(&mut self, features: &FeatureVector) -> Option<MatchResult> {
        let k = self.params.k_neighbors();
        let continuity_weight = self.params.continuity_weight();
        let threshold = self.params.match_threshold();
        let min_hold_ms = self.params.min_hold_ms();

        let feature_array = features.to_array();

        let matches = match self.index.query(&feature_array, k) {
            Ok(m) => m,
            Err(_) => return None,
        };

        if matches.is_empty() {
            return None;
        }

        // Find best match considering continuity
        let mut best_id = matches[0].0;
        let mut best_score = matches[0].1;

        for &(grain_id, distance) in &matches {
            let mut score = distance;

            // Add continuity cost if switching
            if let Some(last_id) = self.last_match {
                if grain_id != last_id {
                    // Prefer staying on current grain
                    score += continuity_weight * 0.5;
                }
            }

            if score < best_score {
                best_score = score;
                best_id = grain_id;
            }
        }

        // Check minimum hold time
        let now = Instant::now();
        let hold_elapsed_ms = now.duration_since(self.last_match_time).as_millis() as f32;
        let can_switch = hold_elapsed_ms >= min_hold_ms;

        // Hysteresis: only switch if significantly better AND hold time elapsed
        let should_switch = if let Some(last_id) = self.last_match {
            if best_id != last_id {
                can_switch && best_score < self.last_match_distance * (1.0 - threshold)
            } else {
                true
            }
        } else {
            true
        };

        if should_switch {
            let changed = self.last_match != Some(best_id);
            if changed {
                self.last_match_time = now;
            }
            self.last_match = Some(best_id);
            self.last_match_distance = best_score;

            Some(MatchResult {
                grain_id: best_id,
                distance: best_score,
                changed,
                muted: false,
                features: feature_array,
            })
        } else {
            self.last_match_distance = self.last_match_distance.min(best_score);
            Some(MatchResult {
                grain_id: self.last_match.unwrap(),
                distance: self.last_match_distance,
                changed: false,
                muted: false,
                features: feature_array,
            })
        }
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.buffer_pos = 0;
        self.last_match = None;
        self.last_match_distance = f32::MAX;
        self.last_match_time = Instant::now();
        self.prev_spectrum.fill(0.0);
    }
}

/// Result of a matching operation
#[derive(Debug, Clone)]
pub struct MatchResult {
    pub grain_id: u32,
    pub distance: f32,
    pub changed: bool,
    pub muted: bool,
    pub features: [f32; 16],
}
