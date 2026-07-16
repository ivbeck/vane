//! A unit-interval score type.
//!
//! Every quality the engine measures — warmth fit, colour harmony, mood
//! affinity — is expressed as a [`Score`]. The constructor clamps, so a
//! `Score` is *always* a finite number in `[0, 1]` and downstream code never
//! has to re-validate.

use serde::{Deserialize, Serialize};

/// A finite value in `[0, 1]`. Construction clamps; NaN becomes `0`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(from = "f32", into = "f32")]
pub struct Score(f32);

impl Score {
    pub const ZERO: Score = Score(0.0);
    pub const MAX: Score = Score(1.0);

    /// Clamp `raw` into the unit interval (NaN maps to zero).
    pub fn clamped(raw: f32) -> Self {
        if raw.is_nan() {
            Score(0.0)
        } else {
            Score(raw.clamp(0.0, 1.0))
        }
    }

    pub fn value(self) -> f32 {
        self.0
    }

    /// Weighted blend of scores. Returns [`Score::ZERO`] when no weight.
    pub fn blend(parts: &[(Score, f32)]) -> Score {
        let total: f32 = parts.iter().map(|(_, w)| w.max(0.0)).sum();
        if total <= f32::EPSILON {
            return Score::ZERO;
        }
        let sum: f32 = parts.iter().map(|(s, w)| s.0 * w.max(0.0)).sum();
        Score::clamped(sum / total)
    }
}

impl From<f32> for Score {
    fn from(raw: f32) -> Self {
        Score::clamped(raw)
    }
}

impl From<Score> for f32 {
    fn from(s: Score) -> f32 {
        s.0
    }
}

impl Eq for Score {}

#[allow(clippy::derive_ord_xor_partial_ord)]
impl Ord for Score {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // Safe: the invariant guarantees both values are finite.
        self.0
            .partial_cmp(&other.0)
            .expect("Score is always finite")
    }
}

#[allow(clippy::derive_ord_xor_partial_ord)]
impl PartialOrd for Score {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_out_of_range_and_nan() {
        assert_eq!(Score::clamped(2.0).value(), 1.0);
        assert_eq!(Score::clamped(-1.0).value(), 0.0);
        assert_eq!(Score::clamped(f32::NAN).value(), 0.0);
    }

    #[test]
    fn blend_is_weighted_average() {
        let s = Score::blend(&[(Score::clamped(1.0), 1.0), (Score::clamped(0.0), 3.0)]);
        assert!((s.value() - 0.25).abs() < 1e-6);
        assert_eq!(Score::blend(&[]), Score::ZERO);
    }
}
