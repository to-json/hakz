use realfft::RealFftPlanner;
use rustfft::num_complex::Complex;

/// Result of BPM estimation
pub struct BpmResult {
    pub bpm: f32,
    /// Confidence of the estimate (0-1)
    pub confidence: f32,
}

/// Estimate the tempo (BPM) of audio.
///
/// Pipeline: multi-band onset envelope → autocorrelation → harmonic enhancement →
/// log-normal prior → peak pick with parabolic interpolation.
pub fn estimate_bpm(
    samples: &[f32],
    sample_rate: u32,
    fft_size: usize,
    hop_size: usize,
) -> BpmResult {
    let fps = sample_rate as f32 / hop_size as f32;
    let ose = onset_strength_envelope(samples, sample_rate, fft_size, hop_size);

    if ose.len() < 4 {
        return BpmResult { bpm: 120.0, confidence: 0.0 };
    }

    // Mean-subtract to remove DC bias, then half-wave rectify
    let mean = ose.iter().sum::<f32>() / ose.len() as f32;
    let centered: Vec<f32> = ose.iter().map(|&x| (x - mean).max(0.0)).collect();

    // Light smoothing (~50ms)
    let smooth_window = (0.05 * fps).round().max(1.0) as usize;
    let smoothed = moving_average(&centered, smooth_window);

    // Autocorrelation via FFT
    let acf = autocorrelate(&smoothed);

    // Search BPM range 60-200
    let min_bpm: f32 = 60.0;
    let max_bpm: f32 = 200.0;
    let min_lag = (fps * 60.0 / max_bpm).floor() as usize;
    let max_lag = ((fps * 60.0 / min_bpm).ceil() as usize).min(acf.len().saturating_sub(1));

    if min_lag >= max_lag || min_lag == 0 {
        return BpmResult { bpm: 120.0, confidence: 0.0 };
    }

    // Harmonic enhancement (Percival & Tzanetakis):
    // acf_enhanced[i] = acf[i] + acf[2i] + acf[4i]
    // Reinforces the fundamental period using energy at harmonics.
    let mut enhanced = vec![0.0_f32; acf.len()];
    for i in min_lag..=max_lag {
        enhanced[i] = acf[i];
        if i * 2 < acf.len() {
            enhanced[i] += acf[i * 2];
        }
        if i * 4 < acf.len() {
            enhanced[i] += acf[i * 4];
        }
    }

    // Find all local maxima in the search range
    let mut candidates: Vec<(usize, f32)> = Vec::new();
    for lag in min_lag..=max_lag {
        let prev = if lag > 0 { enhanced[lag - 1] } else { 0.0 };
        let next = if lag + 1 < enhanced.len() { enhanced[lag + 1] } else { 0.0 };
        if enhanced[lag] > prev && enhanced[lag] >= next && enhanced[lag] > 0.0 {
            candidates.push((lag, enhanced[lag]));
        }
    }

    if candidates.is_empty() {
        // Fallback: global max in range
        let mut best_lag = min_lag;
        let mut best_val = enhanced[min_lag];
        for lag in min_lag..=max_lag {
            if enhanced[lag] > best_val {
                best_val = enhanced[lag];
                best_lag = lag;
            }
        }
        candidates.push((best_lag, best_val));
    }

    // Score each candidate with log-normal prior in log2-BPM space (librosa approach).
    // Centered at 128 BPM, sigma=0.8 octaves — broad enough for 80-200 range,
    // but prevents wild octave errors.
    let log2_center = (128.0_f32).log2();
    let log2_sigma: f32 = 0.8;

    let mut best_score = f32::NEG_INFINITY;
    let mut best_lag = min_lag;
    let mut best_enhanced = 0.0_f32;

    for &(lag, val) in &candidates {
        let bpm = fps * 60.0 / lag as f32;
        let log2_bpm = bpm.log2();
        let prior =
            (-0.5 * ((log2_bpm - log2_center) / log2_sigma).powi(2)).exp();
        let score = val * prior;
        if score > best_score {
            best_score = score;
            best_lag = lag;
            best_enhanced = val;
        }
    }

    // Parabolic interpolation for sub-frame accuracy
    let refined_lag = if best_lag > min_lag && best_lag + 1 <= max_lag {
        let prev = enhanced[best_lag - 1];
        let curr = enhanced[best_lag];
        let next = enhanced[best_lag + 1];
        let denom = prev - 2.0 * curr + next;
        if denom.abs() > 1e-10 {
            best_lag as f32 + 0.5 * (prev - next) / denom
        } else {
            best_lag as f32
        }
    } else {
        best_lag as f32
    };

    let bpm = fps * 60.0 / refined_lag;

    // Confidence: ratio of best enhanced peak to mean enhanced value in range
    let mean_enhanced: f32 = (min_lag..=max_lag)
        .map(|l| enhanced[l].abs())
        .sum::<f32>()
        / (max_lag - min_lag + 1) as f32;
    let confidence = if mean_enhanced > 1e-10 {
        ((best_enhanced / mean_enhanced) / 10.0).clamp(0.0, 1.0)
    } else {
        0.0
    };

    BpmResult { bpm, confidence }
}

/// Multi-band onset strength envelope via weighted spectral flux.
///
/// Splits spectrum into bands, weights kick drum frequencies heavily,
/// de-weights 303/hi-hat ranges. Uses log-compressed magnitudes (Percival)
/// to prevent loud sweeps from dominating.
fn onset_strength_envelope(
    samples: &[f32],
    sample_rate: u32,
    fft_size: usize,
    hop_size: usize,
) -> Vec<f32> {
    let spectrum_size = fft_size / 2 + 1;
    let bin_hz = sample_rate as f32 / fft_size as f32;

    // Band boundaries in bins
    let kick_lo = (60.0 / bin_hz).round() as usize;  // 60 Hz
    let kick_hi = (200.0 / bin_hz).round() as usize; // 200 Hz
    let mid_hi = (2000.0 / bin_hz).round() as usize; // 2000 Hz

    let mut planner = RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(fft_size);
    let scratch_len = fft.get_scratch_len();
    let mut scratch = vec![Complex::new(0.0, 0.0); scratch_len];

    // Hann window
    let window: Vec<f32> = (0..fft_size)
        .map(|i| {
            let t = std::f32::consts::PI * 2.0 * i as f32 / fft_size as f32;
            0.5 * (1.0 - t.cos())
        })
        .collect();

    let log_scale = 1000.0 / fft_size as f32;
    let mut prev_spectrum = vec![0.0_f32; spectrum_size];
    let mut ose = Vec::new();

    let mut pos = 0;
    while pos + fft_size <= samples.len() {
        let mut frame: Vec<f32> = samples[pos..pos + fft_size]
            .iter()
            .zip(window.iter())
            .map(|(s, w)| s * w)
            .collect();

        let mut spectrum = vec![Complex::new(0.0, 0.0); spectrum_size];
        fft.process_with_scratch(&mut frame, &mut spectrum, &mut scratch)
            .expect("FFT failed");

        // Log-compressed magnitudes (Percival): log(1 + 1000 * mag / N)
        let magnitudes: Vec<f32> = spectrum
            .iter()
            .map(|c| (1.0 + c.norm() * log_scale).ln())
            .collect();

        // Multi-band half-wave rectified spectral flux
        let mut kick_flux = 0.0_f32;
        let mut mid_flux = 0.0_f32;
        let mut high_flux = 0.0_f32;

        for (i, (curr, prev)) in magnitudes.iter().zip(prev_spectrum.iter()).enumerate() {
            let diff = (curr - prev).max(0.0);
            if i >= kick_lo && i < kick_hi {
                kick_flux += diff;
            } else if i >= kick_hi && i < mid_hi {
                mid_flux += diff;
            } else if i >= mid_hi {
                high_flux += diff;
            }
        }

        // Weight bands: emphasize kick, de-weight 303 range and hi-hats
        let onset = 2.0 * kick_flux + 0.5 * mid_flux + 0.3 * high_flux;
        ose.push(onset);

        prev_spectrum.copy_from_slice(&magnitudes);
        pos += hop_size;
    }

    ose
}

/// Simple moving average smoothing
fn moving_average(data: &[f32], window: usize) -> Vec<f32> {
    if window <= 1 || data.is_empty() {
        return data.to_vec();
    }
    let half = window / 2;
    let mut result = Vec::with_capacity(data.len());
    for i in 0..data.len() {
        let start = i.saturating_sub(half);
        let end = (i + half + 1).min(data.len());
        let sum: f32 = data[start..end].iter().sum();
        result.push(sum / (end - start) as f32);
    }
    result
}

/// Autocorrelation via FFT: ACF(x) = IFFT(|FFT(x)|^2)
fn autocorrelate(signal: &[f32]) -> Vec<f32> {
    let n = signal.len();
    let padded_len = (2 * n).next_power_of_two();

    let mut planner = RealFftPlanner::<f32>::new();
    let fft_fwd = planner.plan_fft_forward(padded_len);
    let fft_inv = planner.plan_fft_inverse(padded_len);

    let spectrum_size = padded_len / 2 + 1;

    let mut input = vec![0.0_f32; padded_len];
    input[..n].copy_from_slice(signal);

    let mut spectrum = vec![Complex::new(0.0, 0.0); spectrum_size];
    let scratch_len = fft_fwd.get_scratch_len();
    let mut scratch = vec![Complex::new(0.0, 0.0); scratch_len];
    fft_fwd
        .process_with_scratch(&mut input, &mut spectrum, &mut scratch)
        .expect("FFT forward failed");

    for c in spectrum.iter_mut() {
        *c = Complex::new(c.norm_sqr(), 0.0);
    }

    let mut output = vec![0.0_f32; padded_len];
    let scratch_len = fft_inv.get_scratch_len();
    let mut scratch = vec![Complex::new(0.0, 0.0); scratch_len];
    fft_inv
        .process_with_scratch(&mut spectrum, &mut output, &mut scratch)
        .expect("FFT inverse failed");

    let scale = 1.0 / padded_len as f32;
    for v in output.iter_mut() {
        *v *= scale;
    }

    let acf0 = output[0];
    if acf0 > 1e-10 {
        for v in output.iter_mut() {
            *v /= acf0;
        }
    }

    output.truncate(n);
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Generate a synthetic kick drum pattern at exact BPM.
    /// Each kick is a short low-frequency burst (~100 Hz) with quick decay,
    /// more spectrally realistic than a raw impulse.
    fn kick_pattern(bpm: f32, sample_rate: u32, duration_secs: f32) -> Vec<f32> {
        let total_samples = (sample_rate as f32 * duration_secs) as usize;
        let period_samples = (sample_rate as f32 * 60.0 / bpm) as usize;
        let mut samples = vec![0.0_f32; total_samples];
        let kick_len = (sample_rate as f32 * 0.04) as usize; // 40ms kick

        let mut pos = 0;
        while pos < total_samples {
            for i in 0..kick_len.min(total_samples - pos) {
                let t = i as f32 / sample_rate as f32;
                // ~100 Hz sine with exponential decay
                let envelope = (-t * 50.0).exp();
                samples[pos + i] = (100.0 * 2.0 * std::f32::consts::PI * t).sin() * envelope * 0.8;
            }
            pos += period_samples;
        }
        samples
    }

    /// Generate a kick + hi-hat pattern (kick on beats, hi-hat on 8ths)
    fn kick_hihat_pattern(bpm: f32, sample_rate: u32, duration_secs: f32) -> Vec<f32> {
        let total_samples = (sample_rate as f32 * duration_secs) as usize;
        let beat_samples = (sample_rate as f32 * 60.0 / bpm) as usize;
        let eighth_samples = beat_samples / 2;
        let mut samples = vec![0.0_f32; total_samples];

        let kick_len = (sample_rate as f32 * 0.04) as usize;
        let hat_len = (sample_rate as f32 * 0.01) as usize;

        // Kicks on beats
        let mut pos = 0;
        while pos < total_samples {
            for i in 0..kick_len.min(total_samples - pos) {
                let t = i as f32 / sample_rate as f32;
                let envelope = (-t * 50.0).exp();
                samples[pos + i] += (100.0 * 2.0 * std::f32::consts::PI * t).sin() * envelope * 0.8;
            }
            pos += beat_samples;
        }

        // Hi-hats on 8ths (including on-beats, which is typical)
        pos = 0;
        while pos < total_samples {
            for i in 0..hat_len.min(total_samples - pos) {
                let t = i as f32 / sample_rate as f32;
                let envelope = (-t * 200.0).exp();
                // Noise-like: high-frequency content
                let noise = ((i as f32 * 7919.0).sin() * 12345.6).sin();
                samples[pos + i] += noise * envelope * 0.15;
            }
            pos += eighth_samples;
        }

        samples
    }

    #[test]
    fn test_120_bpm() {
        let samples = kick_pattern(120.0, 22050, 8.0);
        let result = estimate_bpm(&samples, 22050, 1024, 256);
        assert!(
            (result.bpm - 120.0).abs() < 2.0,
            "Expected ~120 BPM, got {:.1}",
            result.bpm
        );
        assert!(result.confidence > 0.1, "Low confidence: {:.3}", result.confidence);
    }

    #[test]
    fn test_140_bpm() {
        let samples = kick_pattern(140.0, 22050, 8.0);
        let result = estimate_bpm(&samples, 22050, 1024, 256);
        assert!(
            (result.bpm - 140.0).abs() < 2.0,
            "Expected ~140 BPM, got {:.1}",
            result.bpm
        );
    }

    #[test]
    fn test_90_bpm() {
        let samples = kick_pattern(90.0, 22050, 10.0);
        let result = estimate_bpm(&samples, 22050, 1024, 256);
        assert!(
            (result.bpm - 90.0).abs() < 2.0,
            "Expected ~90 BPM, got {:.1}",
            result.bpm
        );
    }

    #[test]
    fn test_140_with_hihats() {
        // Hi-hats at 8th-note rate should not confuse tempo to 280 or 70
        let samples = kick_hihat_pattern(140.0, 22050, 10.0);
        let result = estimate_bpm(&samples, 22050, 1024, 256);
        assert!(
            (result.bpm - 140.0).abs() < 3.0,
            "Expected ~140 BPM with hi-hats, got {:.1}",
            result.bpm
        );
    }

    #[test]
    fn test_silence_low_confidence() {
        let samples = vec![0.0_f32; 22050 * 4];
        let result = estimate_bpm(&samples, 22050, 1024, 256);
        assert!(
            result.confidence < 0.3,
            "Silence should have low confidence, got {:.3}",
            result.confidence
        );
    }

    #[test]
    fn test_dc_low_confidence() {
        let samples = vec![0.5_f32; 22050 * 4];
        let result = estimate_bpm(&samples, 22050, 1024, 256);
        assert!(
            result.confidence < 0.35,
            "DC signal should have low confidence, got {:.3}",
            result.confidence
        );
    }
}
