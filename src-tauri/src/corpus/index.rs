use kiddo::immutable::float::kdtree::ImmutableKdTree;
use kiddo::SquaredEuclidean;
use serde::{Deserialize, Serialize};
use std::num::NonZero;
use thiserror::Error;

use super::stats::CorpusStats;

#[derive(Debug, Error)]
pub enum IndexError {
    #[error("Empty corpus")]
    EmptyCorpus,
    #[error("Index not built")]
    NotBuilt,
}

/// K-d tree index for fast nearest neighbor search
pub struct CorpusIndex {
    tree: Option<ImmutableKdTree<f32, u32, 16, 32>>,
    grain_ids: Vec<u32>,
    stats: CorpusStats,
}

impl CorpusIndex {
    pub fn new() -> Self {
        Self {
            tree: None,
            grain_ids: Vec::new(),
            stats: CorpusStats::new(),
        }
    }

    /// Build index from feature vectors
    pub fn build(&mut self, features: &[[f32; 16]], grain_ids: &[u32]) -> Result<(), IndexError> {
        if features.is_empty() {
            return Err(IndexError::EmptyCorpus);
        }

        // Compute stats for normalization
        self.stats = CorpusStats::compute(features);

        // Normalize features
        let normalized: Vec<[f32; 16]> = features
            .iter()
            .map(|f| self.stats.normalize(f))
            .collect();

        // Build k-d tree
        self.tree = Some(ImmutableKdTree::new_from_slice(&normalized));
        self.grain_ids = grain_ids.to_vec();

        Ok(())
    }

    /// Query for k nearest neighbors
    pub fn query(&self, features: &[f32; 16], k: usize) -> Result<Vec<(u32, f32)>, IndexError> {
        let tree = self.tree.as_ref().ok_or(IndexError::NotBuilt)?;

        // Normalize query features
        let normalized = self.stats.normalize(features);

        // Query k-d tree
        let results = tree.nearest_n::<SquaredEuclidean>(&normalized, NonZero::new(k).ok_or(IndexError::EmptyCorpus)?);

        // Map to grain IDs with distances
        let matches: Vec<(u32, f32)> = results
            .iter()
            .filter_map(|neighbor| {
                let idx = neighbor.item as usize;
                self.grain_ids.get(idx).map(|&id| (id, neighbor.distance))
            })
            .collect();

        Ok(matches)
    }

    /// Get corpus statistics
    pub fn stats(&self) -> &CorpusStats {
        &self.stats
    }

    /// Check if index is built
    pub fn is_built(&self) -> bool {
        self.tree.is_some()
    }

    /// Get number of indexed items
    pub fn len(&self) -> usize {
        self.grain_ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.grain_ids.is_empty()
    }
}

impl Default for CorpusIndex {
    fn default() -> Self {
        Self::new()
    }
}

/// Serializable index data for project files
#[derive(Serialize, Deserialize)]
pub struct IndexData {
    pub features: Vec<[f32; 16]>,
    pub grain_ids: Vec<u32>,
    pub stats: CorpusStats,
}

impl IndexData {
    pub fn from_index(index: &CorpusIndex, features: &[[f32; 16]]) -> Self {
        Self {
            features: features.to_vec(),
            grain_ids: index.grain_ids.clone(),
            stats: index.stats.clone(),
        }
    }

    pub fn build_index(&self) -> Result<CorpusIndex, IndexError> {
        let mut index = CorpusIndex::new();
        index.build(&self.features, &self.grain_ids)?;
        Ok(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_index_build_and_query() {
        let features = vec![
            [0.0; 16],
            [1.0; 16],
            [2.0; 16],
        ];
        let grain_ids = vec![0, 1, 2];

        let mut index = CorpusIndex::new();
        index.build(&features, &grain_ids).unwrap();

        // Query for nearest to [0.1; 16]
        let query = [0.1; 16];
        let results = index.query(&query, 2).unwrap();

        assert_eq!(results.len(), 2);
        assert_eq!(results[0].0, 0); // Closest should be grain 0
    }
}
