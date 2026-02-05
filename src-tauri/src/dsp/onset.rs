use super::features::spectral_flux;
use super::fft::FftProcessor;

/// Onset detector using spectral flux
pub struct OnsetDetector {
    threshold: f32,
    min_interval_samples: usize,
    prev_spectrum: Vec<f32>,
    samples_since_onset: usize,
}

impl OnsetDetector {
    pub fn new(threshold: f32, min_interval_ms: f32, sample_rate: u32) -> Self {
        let min_interval_samples = (min_interval_ms * sample_rate as f32 / 1000.0) as usize;

        Self {
            threshold,
            min_interval_samples,
            prev_spectrum: Vec::new(),
            samples_since_onset: usize::MAX / 2, // Allow immediate first onset
        }
    }

    /// Check if current spectrum represents an onset
    pub fn is_onset(&mut self, spectrum: &[f32], hop_samples: usize) -> bool {
        self.samples_since_onset += hop_samples;

        if self.prev_spectrum.len() != spectrum.len() {
            self.prev_spectrum = spectrum.to_vec();
            return true; // First frame is always an onset
        }

        let flux = spectral_flux(spectrum, &self.prev_spectrum);

        // Update previous spectrum
        self.prev_spectrum.copy_from_slice(spectrum);

        // Check threshold and minimum interval
        if flux > self.threshold && self.samples_since_onset >= self.min_interval_samples {
            self.samples_since_onset = 0;
            true
        } else {
            false
        }
    }

    /// Reset detector state
    pub fn reset(&mut self) {
        self.prev_spectrum.clear();
        self.samples_since_onset = usize::MAX / 2;
    }
}

/// Grain representing a segment of audio
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Grain {
    pub id: u32,
    pub start_sample: usize,
    pub duration_samples: usize,
    pub features: [f32; 16],
    pub timestamp_ms: f64,
    pub duration_ms: f64,
}

impl Grain {
    pub fn new(id: u32, start_sample: usize, duration_samples: usize, sample_rate: u32) -> Self {
        let sample_rate_f = sample_rate as f64;
        Self {
            id,
            start_sample,
            duration_samples,
            features: [0.0; 16],
            timestamp_ms: (start_sample as f64 / sample_rate_f) * 1000.0,
            duration_ms: (duration_samples as f64 / sample_rate_f) * 1000.0,
        }
    }
}

/// Segment audio into grains at onset points
pub fn segment_audio(
    samples: &[f32],
    sample_rate: u32,
    fft_size: usize,
    hop_size: usize,
    onset_threshold: f32,
    min_grain_ms: f32,
    max_grain_ms: f32,
) -> Vec<Grain> {
    let min_grain_samples = (min_grain_ms * sample_rate as f32 / 1000.0) as usize;
    let max_grain_samples = (max_grain_ms * sample_rate as f32 / 1000.0) as usize;

    let mut fft = FftProcessor::new(fft_size);
    let mut onset_detector = OnsetDetector::new(onset_threshold, min_grain_ms, sample_rate);

    let mut grains = Vec::new();
    let mut onset_points = Vec::new();

    // Detect onsets
    let mut pos = 0;
    let mut spectrum = vec![0.0; fft.spectrum_size()];

    while pos + fft_size <= samples.len() {
        fft.magnitude_spectrum(&samples[pos..pos + fft_size], &mut spectrum);

        if onset_detector.is_onset(&spectrum, hop_size) {
            onset_points.push(pos);
        }

        pos += hop_size;
    }

    // Add end point
    onset_points.push(samples.len());

    // Create grains from onset points
    for i in 0..onset_points.len() - 1 {
        let start = onset_points[i];
        let mut end = onset_points[i + 1];

        // Enforce maximum grain length
        if end - start > max_grain_samples {
            end = start + max_grain_samples;
        }

        // Skip grains that are too short
        if end - start < min_grain_samples {
            continue;
        }

        grains.push(Grain::new(
            grains.len() as u32,
            start,
            end - start,
            sample_rate,
        ));
    }

    grains
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_onset_detection() {
        let mut detector = OnsetDetector::new(0.1, 50.0, 44100);

        // First frame is always onset
        let spectrum = vec![1.0; 100];
        assert!(detector.is_onset(&spectrum, 256));

        // Same spectrum - no onset
        assert!(!detector.is_onset(&spectrum, 256));

        // Changed spectrum - onset
        let spectrum2 = vec![2.0; 100];
        // Need to wait for min_interval
        for _ in 0..20 {
            detector.is_onset(&spectrum, 256);
        }
        assert!(detector.is_onset(&spectrum2, 256));
    }
}
