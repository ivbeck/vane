//! A small, dependency-free k-nearest-neighbour classifier.
//!
//! Vane trains it *on the user's own wardrobe*: every garment whose photo was
//! analysed contributes a `(feature vector, category)` example. When a new
//! photo arrives, the classifier suggests a category with a confidence score.
//! No pre-trained weights, no network — the model literally lives in the
//! user's closet and improves as it grows.

use crate::score::Score;
use serde::{Deserialize, Serialize};
use std::hash::Hash;

/// Dimensionality of image feature vectors: 12 hue bins + 4 statistics.
pub const FEATURE_DIM: usize = 16;

/// A fixed-size feature vector. The size is part of the type, so mixing
/// vectors from incompatible feature pipelines cannot compile.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Features(#[serde(with = "serde_arrays")] [f32; FEATURE_DIM]);

/// Serde helper for fixed-size float arrays via Vec.
mod serde_arrays {
    use super::FEATURE_DIM;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(v: &[f32; FEATURE_DIM], s: S) -> Result<S::Ok, S::Error> {
        v.as_slice().serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[f32; FEATURE_DIM], D::Error> {
        let v = Vec::<f32>::deserialize(d)?;
        v.try_into()
            .map_err(|v: Vec<f32>| serde::de::Error::invalid_length(v.len(), &"16 floats"))
    }
}

impl Features {
    pub fn new(values: [f32; FEATURE_DIM]) -> Self {
        Features(values.map(|x| if x.is_finite() { x } else { 0.0 }))
    }

    pub fn as_slice(&self) -> &[f32; FEATURE_DIM] {
        &self.0
    }

    /// Squared Euclidean distance.
    pub fn distance_sq(&self, other: &Features) -> f32 {
        self.0
            .iter()
            .zip(other.0.iter())
            .map(|(a, b)| (a - b) * (a - b))
            .sum()
    }
}

/// A prediction with its confidence.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prediction<L> {
    pub label: L,
    pub confidence: Score,
}

/// Distance-weighted k-nearest-neighbour classifier.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KnnClassifier<L> {
    examples: Vec<(Features, L)>,
}

impl<L: Copy + Eq + Hash> KnnClassifier<L> {
    pub fn new() -> Self {
        KnnClassifier {
            examples: Vec::new(),
        }
    }

    /// Build a classifier from labelled examples.
    pub fn fit(examples: impl IntoIterator<Item = (Features, L)>) -> Self {
        KnnClassifier {
            examples: examples.into_iter().collect(),
        }
    }

    pub fn push(&mut self, features: Features, label: L) {
        self.examples.push((features, label));
    }

    pub fn len(&self) -> usize {
        self.examples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.examples.is_empty()
    }

    /// Predict a label by distance-weighted vote among the `k` nearest
    /// examples. Returns `None` when the model has no training data —
    /// the caller must handle the cold-start case explicitly.
    pub fn predict(&self, query: &Features, k: usize) -> Option<Prediction<L>> {
        if self.examples.is_empty() || k == 0 {
            return None;
        }
        let mut dists: Vec<(f32, L)> = self
            .examples
            .iter()
            .map(|(f, l)| (f.distance_sq(query), *l))
            .collect();
        dists.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        dists.truncate(k);

        let mut votes: std::collections::HashMap<L, f32> = std::collections::HashMap::new();
        let mut total = 0.0f32;
        for (d, l) in &dists {
            let w = 1.0 / (d + 1e-3); // inverse-distance weighting
            *votes.entry(*l).or_insert(0.0) += w;
            total += w;
        }
        let (label, weight) = votes
            .into_iter()
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))?;
        Some(Prediction {
            label,
            confidence: Score::clamped(weight / total),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feat(first: f32) -> Features {
        let mut v = [0.0f32; FEATURE_DIM];
        v[0] = first;
        Features::new(v)
    }

    #[test]
    fn empty_model_declines_to_guess() {
        let knn: KnnClassifier<u8> = KnnClassifier::new();
        assert!(knn.predict(&feat(0.5), 3).is_none());
    }

    #[test]
    fn nearest_cluster_wins() {
        let knn = KnnClassifier::fit([
            (feat(0.1), 'a'),
            (feat(0.15), 'a'),
            (feat(0.9), 'b'),
            (feat(0.95), 'b'),
        ]);
        let p = knn.predict(&feat(0.12), 3).unwrap();
        assert_eq!(p.label, 'a');
        assert!(p.confidence.value() > 0.5);
        let p = knn.predict(&feat(0.92), 3).unwrap();
        assert_eq!(p.label, 'b');
    }

    #[test]
    fn nan_features_are_sanitised() {
        let mut v = [0.0f32; FEATURE_DIM];
        v[3] = f32::NAN;
        let f = Features::new(v);
        assert_eq!(f.as_slice()[3], 0.0);
    }

    #[test]
    fn features_serde_roundtrip() {
        let f = feat(0.42);
        let json = serde_json::to_string(&f).unwrap();
        let back: Features = serde_json::from_str(&json).unwrap();
        assert_eq!(f, back);
    }
}
