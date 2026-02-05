use realfft::{RealFftPlanner, RealToComplex};
use rustfft::num_complex::Complex;
use std::sync::Arc;

pub struct FftProcessor {
    fft: Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    scratch: Vec<Complex<f32>>,
    fft_size: usize,
}

impl FftProcessor {
    pub fn new(fft_size: usize) -> Self {
        let mut planner = RealFftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(fft_size);

        // Hann window
        let window: Vec<f32> = apodize::hanning_iter(fft_size)
            .map(|x| x as f32)
            .collect();

        let scratch_len = fft.get_scratch_len();
        let scratch = vec![Complex::new(0.0, 0.0); scratch_len];

        Self {
            fft,
            window,
            scratch,
            fft_size,
        }
    }

    pub fn fft_size(&self) -> usize {
        self.fft_size
    }

    pub fn spectrum_size(&self) -> usize {
        self.fft_size / 2 + 1
    }

    /// Compute magnitude spectrum from windowed samples
    pub fn process(&mut self, samples: &[f32], output: &mut [Complex<f32>]) {
        assert_eq!(samples.len(), self.fft_size);
        assert_eq!(output.len(), self.spectrum_size());

        // Apply window and copy to mutable buffer
        let mut input: Vec<f32> = samples
            .iter()
            .zip(self.window.iter())
            .map(|(s, w)| s * w)
            .collect();

        self.fft
            .process_with_scratch(&mut input, output, &mut self.scratch)
            .expect("FFT processing failed");
    }

    /// Compute power spectrum (squared magnitudes)
    pub fn power_spectrum(&mut self, samples: &[f32], output: &mut [f32]) {
        let mut spectrum = vec![Complex::new(0.0, 0.0); self.spectrum_size()];
        self.process(samples, &mut spectrum);

        for (i, c) in spectrum.iter().enumerate() {
            output[i] = c.norm_sqr();
        }
    }

    /// Compute magnitude spectrum
    pub fn magnitude_spectrum(&mut self, samples: &[f32], output: &mut [f32]) {
        let mut spectrum = vec![Complex::new(0.0, 0.0); self.spectrum_size()];
        self.process(samples, &mut spectrum);

        for (i, c) in spectrum.iter().enumerate() {
            output[i] = c.norm();
        }
    }
}

/// Overlap-add FFT analyzer for continuous audio
pub struct OverlapAddAnalyzer {
    fft: FftProcessor,
    hop_size: usize,
    buffer: Vec<f32>,
    buffer_pos: usize,
}

impl OverlapAddAnalyzer {
    pub fn new(fft_size: usize, hop_size: usize) -> Self {
        Self {
            fft: FftProcessor::new(fft_size),
            hop_size,
            buffer: vec![0.0; fft_size],
            buffer_pos: 0,
        }
    }

    pub fn fft_size(&self) -> usize {
        self.fft.fft_size()
    }

    pub fn hop_size(&self) -> usize {
        self.hop_size
    }

    pub fn spectrum_size(&self) -> usize {
        self.fft.spectrum_size()
    }

    /// Process samples, calling callback for each complete frame
    pub fn process<F>(&mut self, samples: &[f32], mut callback: F)
    where
        F: FnMut(&[f32], &mut FftProcessor),
    {
        for &sample in samples {
            self.buffer[self.buffer_pos] = sample;
            self.buffer_pos += 1;

            if self.buffer_pos >= self.fft.fft_size() {
                // Process complete frame
                callback(&self.buffer, &mut self.fft);

                // Shift buffer by hop size
                let fft_size = self.fft.fft_size();
                self.buffer.copy_within(self.hop_size..fft_size, 0);
                self.buffer_pos = fft_size - self.hop_size;
            }
        }
    }

    /// Reset internal state
    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.buffer_pos = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fft_sizes() {
        let fft = FftProcessor::new(2048);
        assert_eq!(fft.fft_size(), 2048);
        assert_eq!(fft.spectrum_size(), 1025);
    }

    #[test]
    fn test_dc_signal() {
        let mut fft = FftProcessor::new(256);
        let samples: Vec<f32> = vec![1.0; 256];
        let mut output = vec![0.0; fft.spectrum_size()];
        fft.magnitude_spectrum(&samples, &mut output);

        // DC bin should have energy, others minimal
        assert!(output[0] > output[10]);
    }
}
