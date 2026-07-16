//! Lightweight preference learning from 👍/👎 feedback.
//!
//! A per-garment affinity weight in `[-1, 1]` gets a bounded additive update
//! on every reaction (a tiny online learner, perceptron-style). The engine
//! folds these weights into outfit scores, so disliked pieces fade out and
//! favourites surface — no gradient descent, no opaque model.

use crate::domain::GarmentId;
use crate::score::Score;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const LIKE_STEP: f32 = 0.15;
const DISLIKE_STEP: f32 = 0.25; // dislikes should bite harder than likes

/// The user's reaction to a recommendation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reaction {
    Like,
    Dislike,
}

/// Learned per-garment affinities.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PreferenceModel {
    weights: BTreeMap<GarmentId, f32>,
}

impl PreferenceModel {
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply a reaction to every garment in the outfit.
    pub fn learn(&mut self, garments: impl IntoIterator<Item = GarmentId>, reaction: Reaction) {
        let step = match reaction {
            Reaction::Like => LIKE_STEP,
            Reaction::Dislike => -DISLIKE_STEP,
        };
        for id in garments {
            let w = self.weights.entry(id).or_insert(0.0);
            *w = (*w + step).clamp(-1.0, 1.0);
        }
    }

    /// Raw affinity in `[-1, 1]`; unknown garments are neutral (0).
    pub fn affinity(&self, id: GarmentId) -> f32 {
        self.weights.get(&id).copied().unwrap_or(0.0)
    }

    /// Affinity mapped onto the unit interval for score blending
    /// (0 = hated, 0.5 = neutral, 1 = loved).
    pub fn affinity_score(&self, id: GarmentId) -> Score {
        Score::clamped(0.5 + self.affinity(id) / 2.0)
    }

    /// Drop weights for garments that no longer exist.
    pub fn retain_known(&mut self, exists: impl Fn(GarmentId) -> bool) {
        self.weights.retain(|id, _| exists(*id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Category, Garment, Wardrobe};

    #[test]
    fn likes_raise_and_dislikes_lower_bounded() {
        let mut w = Wardrobe::new();
        let tee = w.add(Garment::new("tee", Category::TShirt, vec![]));

        let mut prefs = PreferenceModel::new();
        assert_eq!(prefs.affinity_score(tee).value(), 0.5);

        prefs.learn([tee], Reaction::Like);
        assert!(prefs.affinity(tee) > 0.0);

        for _ in 0..20 {
            prefs.learn([tee], Reaction::Dislike);
        }
        assert_eq!(prefs.affinity(tee), -1.0); // clamped, never below
        assert_eq!(prefs.affinity_score(tee).value(), 0.0);
    }
}
