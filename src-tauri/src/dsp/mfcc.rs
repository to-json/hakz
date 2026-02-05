use std::f32::consts::PI;

/// Mel-frequency cepstral coefficients extractor
pub struct MfccExtractor {
    sample_rate: f32,
    fft_size: usize,
    num_filters: usize,
    num_coeffs: usize,
    mel_filterbank: Vec<Vec<f32>>,
    dct_matrix: Vec<Vec<f32>>,
}

impl MfccExtractor {
    pub fn new(sample_rate: u32, fft_size: usize, num_filters: usize, num_coeffs: usize) -> Self {
        let sample_rate = sample_rate as f32;
        let spectrum_size = fft_size / 2 + 1;

        let mel_filterbank = create_mel_filterbank(sample_rate, fft_size, num_filters, spectrum_size);
        let dct_matrix = create_dct_matrix(num_filters, num_coeffs);

        Self {
            sample_rate,
            fft_size,
            num_filters,
            num_coeffs,
            mel_filterbank,
            dct_matrix,
        }
    }

    /// Extract MFCCs from power spectrum
    pub fn extract(&self, power_spectrum: &[f32], output: &mut [f32]) {
        assert_eq!(power_spectrum.len(), self.fft_size / 2 + 1);
        assert!(output.len() >= self.num_coeffs);

        // Apply mel filterbank
        let mut mel_energies = vec![0.0f32; self.num_filters];
        for (i, filter) in self.mel_filterbank.iter().enumerate() {
            let mut sum = 0.0;
            for (j, &weight) in filter.iter().enumerate() {
                if j < power_spectrum.len() {
                    sum += power_spectrum[j] * weight;
                }
            }
            // Log compression with floor to avoid log(0)
            mel_energies[i] = (sum + 1e-10).ln();
        }

        // Apply DCT to get MFCCs
        for (i, row) in self.dct_matrix.iter().enumerate() {
            let mut sum = 0.0;
            for (j, &weight) in row.iter().enumerate() {
                sum += mel_energies[j] * weight;
            }
            output[i] = sum;
        }
    }

    pub fn num_coeffs(&self) -> usize {
        self.num_coeffs
    }
}

/// Convert frequency to mel scale
fn hz_to_mel(hz: f32) -> f32 {
    2595.0 * (1.0 + hz / 700.0).log10()
}

/// Convert mel to frequency
fn mel_to_hz(mel: f32) -> f32 {
    700.0 * (10.0f32.powf(mel / 2595.0) - 1.0)
}

/// Create triangular mel filterbank
fn create_mel_filterbank(
    sample_rate: f32,
    fft_size: usize,
    num_filters: usize,
    spectrum_size: usize,
) -> Vec<Vec<f32>> {
    let low_freq = 0.0;
    let high_freq = sample_rate / 2.0;

    let low_mel = hz_to_mel(low_freq);
    let high_mel = hz_to_mel(high_freq);

    // Mel points evenly spaced
    let mel_points: Vec<f32> = (0..=num_filters + 1)
        .map(|i| low_mel + (high_mel - low_mel) * (i as f32) / (num_filters as f32 + 1.0))
        .collect();

    // Convert back to Hz
    let hz_points: Vec<f32> = mel_points.iter().map(|&m| mel_to_hz(m)).collect();

    // Convert to FFT bin indices
    let bin_points: Vec<usize> = hz_points
        .iter()
        .map(|&hz| ((fft_size as f32 + 1.0) * hz / sample_rate).floor() as usize)
        .collect();

    // Create triangular filters
    let mut filterbank = vec![vec![0.0f32; spectrum_size]; num_filters];

    for i in 0..num_filters {
        let start = bin_points[i];
        let center = bin_points[i + 1];
        let end = bin_points[i + 2];

        // Rising slope
        for j in start..center {
            if j < spectrum_size && center > start {
                filterbank[i][j] = (j - start) as f32 / (center - start) as f32;
            }
        }

        // Falling slope
        for j in center..end {
            if j < spectrum_size && end > center {
                filterbank[i][j] = (end - j) as f32 / (end - center) as f32;
            }
        }
    }

    filterbank
}

/// Create DCT-II matrix for MFCC computation
fn create_dct_matrix(num_filters: usize, num_coeffs: usize) -> Vec<Vec<f32>> {
    let mut matrix = vec![vec![0.0f32; num_filters]; num_coeffs];

    let scale = (2.0 / num_filters as f32).sqrt();

    for i in 0..num_coeffs {
        for j in 0..num_filters {
            matrix[i][j] = scale * (PI * (i as f32) * ((j as f32) + 0.5) / (num_filters as f32)).cos();
        }
    }

    // First coefficient uses different scale
    let scale0 = (1.0 / num_filters as f32).sqrt();
    for j in 0..num_filters {
        matrix[0][j] = scale0;
    }

    matrix
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mel_conversion() {
        let hz = 1000.0;
        let mel = hz_to_mel(hz);
        let back = mel_to_hz(mel);
        assert!((back - hz).abs() < 0.01);
    }

    #[test]
    fn test_mfcc_extraction() {
        let extractor = MfccExtractor::new(44100, 2048, 26, 13);
        let power_spectrum = vec![1.0; 1025];
        let mut mfcc = vec![0.0; 13];
        extractor.extract(&power_spectrum, &mut mfcc);

        // Should produce finite values
        for &c in &mfcc {
            assert!(c.is_finite());
        }
    }
}
