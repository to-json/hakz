use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::Path;
use thiserror::Error;
use tracing::info;

use super::grain::{Corpus, GrainInfo};
use super::index::IndexData;
use super::stats::CorpusStats;

#[derive(Debug, Error)]
pub enum ProjectError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Serialization error: {0}")]
    Serialization(#[from] bincode::Error),
    #[error("Invalid project file")]
    InvalidFormat,
}

/// Project metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectMetadata {
    pub name: String,
    pub created: String,
    pub modified: String,
    pub version: u32,
}

impl ProjectMetadata {
    pub fn new(name: String) -> Self {
        let now = chrono_lite_now();
        Self {
            name,
            created: now.clone(),
            modified: now,
            version: 1,
        }
    }
}

/// Minimal time function without chrono dependency
fn chrono_lite_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!("{}", duration.as_secs())
}

/// 2D projection coordinates for visualization
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectionCoords {
    pub coords: Vec<[f32; 2]>,
    pub method: String, // "pca" or "umap"
}

/// Complete project file format
#[derive(Serialize, Deserialize)]
pub struct ProjectFile {
    pub metadata: ProjectMetadata,
    pub video_path: String,
    pub video_width: u32,
    pub video_height: u32,
    pub video_duration_ms: f64,
    pub sample_rate: u32,
    pub grains: Vec<GrainInfo>,
    pub audio_data: Vec<Vec<f32>>, // Per-grain audio
    pub stats: CorpusStats,
    pub index_data: IndexData,
    pub projection: Option<ProjectionCoords>,
    pub thumbnails: Vec<Option<String>>, // Base64 encoded thumbnails
}

impl ProjectFile {
    /// Create from corpus and index
    pub fn from_corpus(
        corpus: &Corpus,
        index_data: IndexData,
        projection: Option<ProjectionCoords>,
    ) -> Self {
        let grains: Vec<GrainInfo> = corpus.grains.iter().map(GrainInfo::from).collect();
        let audio_data: Vec<Vec<f32>> = corpus.grains.iter().map(|g| g.audio_data.clone()).collect();
        let thumbnails: Vec<Option<String>> = corpus
            .grains
            .iter()
            .map(|g| g.thumbnail_data.clone())
            .collect();

        Self {
            metadata: ProjectMetadata::new(
                Path::new(&corpus.video_path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("untitled")
                    .to_string(),
            ),
            video_path: corpus.video_path.clone(),
            video_width: corpus.video_width,
            video_height: corpus.video_height,
            video_duration_ms: corpus.video_duration_ms,
            sample_rate: corpus.sample_rate,
            grains,
            audio_data,
            stats: index_data.stats.clone(),
            index_data,
            projection,
            thumbnails,
        }
    }

    /// Save to file
    pub fn save<P: AsRef<Path>>(&self, path: P) -> Result<(), ProjectError> {
        let file = File::create(path)?;
        let writer = BufWriter::new(file);
        bincode::serialize_into(writer, self)?;
        info!("Project saved with {} grains", self.grains.len());
        Ok(())
    }

    /// Load from file
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, ProjectError> {
        let file = File::open(path)?;
        let reader = BufReader::new(file);
        let project: Self = bincode::deserialize_from(reader)?;
        info!("Project loaded with {} grains", project.grains.len());
        Ok(project)
    }

    /// Get grain count
    pub fn grain_count(&self) -> usize {
        self.grains.len()
    }
}

/// Simple PCA for 2D projection
pub fn compute_pca_projection(features: &[[f32; 16]], stats: &CorpusStats) -> ProjectionCoords {
    use nalgebra::{DMatrix, DVector};

    if features.is_empty() {
        return ProjectionCoords {
            coords: Vec::new(),
            method: "pca".to_string(),
        };
    }

    let n = features.len();
    let d = 16;

    // Normalize features
    let normalized: Vec<[f32; 16]> = features.iter().map(|f| stats.normalize(f)).collect();

    // Create data matrix (n x d)
    let data: Vec<f64> = normalized
        .iter()
        .flat_map(|f| f.iter().map(|&x| x as f64))
        .collect();

    let matrix = DMatrix::from_row_slice(n, d, &data);

    // Compute covariance matrix
    let mean = matrix.row_mean();
    let centered = matrix.clone() - DMatrix::from_fn(n, d, |_, j| mean[j]);
    let cov = (&centered.transpose() * &centered) / (n as f64 - 1.0);

    // Simple power iteration for top 2 eigenvectors
    let mut v1 = DVector::from_element(d, 1.0 / (d as f64).sqrt());
    let mut v2 = DVector::from_element(d, 1.0 / (d as f64).sqrt());
    v2[0] = -v2[0]; // Make orthogonal start

    // Power iteration for first eigenvector
    for _ in 0..100 {
        v1 = &cov * &v1;
        v1.normalize_mut();
    }

    // Gram-Schmidt orthogonalization for second
    for _ in 0..100 {
        v2 = &cov * &v2;
        v2 -= v1.dot(&v2) * &v1;
        if v2.norm() > 1e-10 {
            v2.normalize_mut();
        }
    }

    // Project data onto first 2 principal components
    let coords: Vec<[f32; 2]> = centered
        .row_iter()
        .map(|row| {
            let row_vec = row.transpose();
            [row_vec.dot(&v1) as f32, row_vec.dot(&v2) as f32]
        })
        .collect();

    ProjectionCoords {
        coords,
        method: "pca".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_project_roundtrip() {
        let mut corpus = Corpus::new("/test/video.mp4".to_string(), 44100);
        let mut grain = super::super::grain::CorpusGrain::new(0, 0, 1024, 44100);
        grain.features = [1.0; 16];
        corpus.add_grain(grain);

        let features: Vec<[f32; 16]> = corpus.grains.iter().map(|g| g.features).collect();
        let grain_ids: Vec<u32> = corpus.grains.iter().map(|g| g.id).collect();

        let mut index = super::super::index::CorpusIndex::new();
        index.build(&features, &grain_ids).unwrap();

        let index_data = super::super::index::IndexData::from_index(&index, &features);
        let project = ProjectFile::from_corpus(&corpus, index_data, None);

        assert_eq!(project.grain_count(), 1);
    }
}
