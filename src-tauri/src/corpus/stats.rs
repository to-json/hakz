use serde::{Deserialize, Serialize};

/// Corpus statistics for feature normalization
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorpusStats {
    pub mean: [f32; 16],
    pub std: [f32; 16],
    pub min: [f32; 16],
    pub max: [f32; 16],
}

impl CorpusStats {
    pub fn new() -> Self {
        Self {
            mean: [0.0; 16],
            std: [1.0; 16],
            min: [f32::MAX; 16],
            max: [f32::MIN; 16],
        }
    }

    /// Compute statistics from feature vectors
    pub fn compute(features: &[[f32; 16]]) -> Self {
        if features.is_empty() {
            return Self::new();
        }

        let n = features.len() as f32;

        // Compute mean
        let mut mean = [0.0f32; 16];
        for f in features {
            for (i, &v) in f.iter().enumerate() {
                mean[i] += v;
            }
        }
        for m in &mut mean {
            *m /= n;
        }

        // Compute std and min/max
        let mut variance = [0.0f32; 16];
        let mut min = [f32::MAX; 16];
        let mut max = [f32::MIN; 16];

        for f in features {
            for (i, &v) in f.iter().enumerate() {
                let diff = v - mean[i];
                variance[i] += diff * diff;
                min[i] = min[i].min(v);
                max[i] = max[i].max(v);
            }
        }

        let mut std = [0.0f32; 16];
        for i in 0..16 {
            std[i] = (variance[i] / n).sqrt();
            if std[i] < 1e-6 {
                std[i] = 1.0; // Avoid division by zero
            }
        }

        Self { mean, std, min, max }
    }

    /// Dimensions to zero out in distance calculations.
    /// RMS (index 14) is excluded — loudness should not influence timbral matching.
    const MASKED_DIMS: [usize; 1] = [14];

    /// Normalize a feature vector for KD-tree indexing/querying.
    /// Masked dimensions are set to 0 so they contribute no distance.
    pub fn normalize(&self, features: &[f32; 16]) -> [f32; 16] {
        let mut normalized = [0.0f32; 16];
        for i in 0..16 {
            normalized[i] = (features[i] - self.mean[i]) / self.std[i];
        }
        for &dim in &Self::MASKED_DIMS {
            normalized[dim] = 0.0;
        }
        normalized
    }

    /// Denormalize a feature vector
    pub fn denormalize(&self, normalized: &[f32; 16]) -> [f32; 16] {
        let mut features = [0.0f32; 16];
        for i in 0..16 {
            features[i] = normalized[i] * self.std[i] + self.mean[i];
        }
        features
    }
}

impl Default for CorpusStats {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stats_computation() {
        let features = vec![
            [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0],
            [2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0],
        ];

        let stats = CorpusStats::compute(&features);

        assert!((stats.mean[0] - 1.5).abs() < 0.001);
        assert!((stats.min[0] - 1.0).abs() < 0.001);
        assert!((stats.max[0] - 2.0).abs() < 0.001);
    }

    #[test]
    fn test_normalization_roundtrip() {
        let features = vec![
            [1.0; 16],
            [2.0; 16],
            [3.0; 16],
        ];

        let stats = CorpusStats::compute(&features);
        let original = [2.0f32; 16];
        let normalized = stats.normalize(&original);
        let recovered = stats.denormalize(&normalized);

        for i in 0..16 {
            assert!((original[i] - recovered[i]).abs() < 0.001);
        }
    }
}
