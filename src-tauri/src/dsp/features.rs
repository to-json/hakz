use serde::{Deserialize, Serialize};

/// Feature vector for a single grain (16 dimensions)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureVector {
    pub mfcc: [f32; 13],      // MFCCs 0-12
    pub centroid: f32,        // Spectral centroid
    pub rms: f32,             // Root mean square (loudness)
    pub zcr: f32,             // Zero crossing rate
}

impl FeatureVector {
    pub fn new() -> Self {
        Self {
            mfcc: [0.0; 13],
            centroid: 0.0,
            rms: 0.0,
            zcr: 0.0,
        }
    }

    /// Convert to flat array for KD-tree
    pub fn to_array(&self) -> [f32; 16] {
        let mut arr = [0.0; 16];
        arr[..13].copy_from_slice(&self.mfcc);
        arr[13] = self.centroid;
        arr[14] = self.rms;
        arr[15] = self.zcr;
        arr
    }

    /// Create from flat array
    pub fn from_array(arr: &[f32; 16]) -> Self {
        let mut mfcc = [0.0; 13];
        mfcc.copy_from_slice(&arr[..13]);
        Self {
            mfcc,
            centroid: arr[13],
            rms: arr[14],
            zcr: arr[15],
        }
    }
}

impl Default for FeatureVector {
    fn default() -> Self {
        Self::new()
    }
}

/// Compute spectral centroid from magnitude spectrum
/// Returns normalized centroid in range [0, 1]
pub fn spectral_centroid(magnitudes: &[f32], sample_rate: f32, fft_size: usize) -> f32 {
    let nyquist = sample_rate / 2.0;
    let bin_width = nyquist / magnitudes.len() as f32;

    let mut weighted_sum = 0.0f32;
    let mut total_magnitude = 0.0f32;

    for (i, &mag) in magnitudes.iter().enumerate() {
        let freq = (i as f32) * bin_width;
        weighted_sum += freq * mag;
        total_magnitude += mag;
    }

    if total_magnitude > 1e-10 {
        // Normalize to [0, 1] range
        (weighted_sum / total_magnitude) / nyquist
    } else {
        0.0
    }
}

/// Compute RMS (root mean square) energy
pub fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }

    let sum_sq: f32 = samples.iter().map(|&s| s * s).sum();
    (sum_sq / samples.len() as f32).sqrt()
}

/// Compute zero crossing rate
/// Returns normalized rate in range [0, 1]
pub fn zero_crossing_rate(samples: &[f32]) -> f32 {
    if samples.len() < 2 {
        return 0.0;
    }

    let mut crossings = 0;
    for i in 1..samples.len() {
        if (samples[i] >= 0.0) != (samples[i - 1] >= 0.0) {
            crossings += 1;
        }
    }

    crossings as f32 / (samples.len() - 1) as f32
}

/// Compute spectral flux (used for onset detection)
pub fn spectral_flux(current: &[f32], previous: &[f32]) -> f32 {
    assert_eq!(current.len(), previous.len());

    let mut flux = 0.0f32;
    for (curr, prev) in current.iter().zip(previous.iter()) {
        let diff = curr - prev;
        if diff > 0.0 {
            flux += diff * diff;
        }
    }
    flux.sqrt()
}

/// Compute spectral flatness (measure of noisiness)
/// Returns value in range [0, 1] where 1 = white noise, 0 = pure tone
pub fn spectral_flatness(magnitudes: &[f32]) -> f32 {
    if magnitudes.is_empty() {
        return 0.0;
    }

    let epsilon = 1e-10;

    // Geometric mean (using log for numerical stability)
    let log_sum: f32 = magnitudes.iter().map(|&m| (m + epsilon).ln()).sum();
    let geometric_mean = (log_sum / magnitudes.len() as f32).exp();

    // Arithmetic mean
    let arithmetic_mean: f32 = magnitudes.iter().sum::<f32>() / magnitudes.len() as f32;

    if arithmetic_mean > epsilon {
        geometric_mean / arithmetic_mean
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rms() {
        let samples = [1.0, -1.0, 1.0, -1.0];
        let result = rms(&samples);
        assert!((result - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_zcr() {
        let samples = [1.0, -1.0, 1.0, -1.0];
        let result = zero_crossing_rate(&samples);
        assert!((result - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_spectral_centroid() {
        // All energy in low frequencies
        let mut mags = vec![0.0; 100];
        mags[1] = 1.0;
        let centroid = spectral_centroid(&mags, 44100.0, 2048);
        assert!(centroid < 0.1);

        // All energy in high frequencies
        let mut mags = vec![0.0; 100];
        mags[99] = 1.0;
        let centroid = spectral_centroid(&mags, 44100.0, 2048);
        assert!(centroid > 0.9);
    }
}
