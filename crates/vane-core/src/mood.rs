//! Mood → style mapping, grounded in colour-psychology heuristics.
//!
//! Each [`Mood`] defines the hue families, saturation/lightness bands and
//! contrast level that tend to *express* it. The engine scores garment
//! colours against the active mood; no black boxes, every preference is a
//! plain number you can read below.

use crate::color::{Hue, Rgb};
use crate::score::Score;
use serde::{Deserialize, Serialize};

/// How the user wants to feel (or present) today.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Mood {
    Energetic,
    Calm,
    Confident,
    Playful,
    Cozy,
    Serious,
}

impl Mood {
    pub const ALL: [Mood; 6] = [
        Mood::Energetic,
        Mood::Calm,
        Mood::Confident,
        Mood::Playful,
        Mood::Cozy,
        Mood::Serious,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Mood::Energetic => "Energetic",
            Mood::Calm => "Calm",
            Mood::Confident => "Confident",
            Mood::Playful => "Playful",
            Mood::Cozy => "Cozy",
            Mood::Serious => "Serious",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Mood::Energetic => "⚡",
            Mood::Calm => "🌊",
            Mood::Confident => "🔥",
            Mood::Playful => "🎈",
            Mood::Cozy => "🍂",
            Mood::Serious => "🖤",
        }
    }

    pub fn profile(self) -> MoodProfile {
        match self {
            Mood::Energetic => MoodProfile {
                favored_hues: &[(0.0, 25.0), (25.0, 25.0), (55.0, 20.0)], // reds → yellows
                saturation: Band {
                    center: 0.8,
                    width: 0.35,
                },
                lightness: Band {
                    center: 0.55,
                    width: 0.4,
                },
                neutral_affinity: 0.35,
                formality_nudge: 0.0,
            },
            Mood::Calm => MoodProfile {
                favored_hues: &[(200.0, 40.0), (150.0, 35.0)], // blues, sea greens
                saturation: Band {
                    center: 0.35,
                    width: 0.3,
                },
                lightness: Band {
                    center: 0.65,
                    width: 0.35,
                },
                neutral_affinity: 0.75,
                formality_nudge: 0.0,
            },
            Mood::Confident => MoodProfile {
                favored_hues: &[(0.0, 20.0), (345.0, 20.0), (230.0, 25.0)], // red, navy
                saturation: Band {
                    center: 0.65,
                    width: 0.35,
                },
                lightness: Band {
                    center: 0.35,
                    width: 0.35,
                },
                neutral_affinity: 0.7, // black is a power colour
                formality_nudge: 0.6,
            },
            Mood::Playful => MoodProfile {
                favored_hues: &[(300.0, 40.0), (35.0, 30.0), (170.0, 30.0)], // pinks, oranges, mint
                saturation: Band {
                    center: 0.75,
                    width: 0.4,
                },
                lightness: Band {
                    center: 0.7,
                    width: 0.35,
                },
                neutral_affinity: 0.3,
                formality_nudge: -0.6,
            },
            Mood::Cozy => MoodProfile {
                favored_hues: &[(25.0, 30.0), (40.0, 25.0)], // browns, caramel, rust
                saturation: Band {
                    center: 0.4,
                    width: 0.35,
                },
                lightness: Band {
                    center: 0.45,
                    width: 0.4,
                },
                neutral_affinity: 0.8,
                formality_nudge: -0.4,
            },
            Mood::Serious => MoodProfile {
                favored_hues: &[(220.0, 30.0)], // navy
                saturation: Band {
                    center: 0.25,
                    width: 0.3,
                },
                lightness: Band {
                    center: 0.3,
                    width: 0.3,
                },
                neutral_affinity: 0.9,
                formality_nudge: 0.8,
            },
        }
    }

    /// How well one colour expresses this mood.
    pub fn color_affinity(self, color: Rgb) -> Score {
        let profile = self.profile();
        let hsv = color.to_hsv();
        if color.is_neutral() {
            return Score::clamped(profile.neutral_affinity);
        }
        let hue_score = profile
            .favored_hues
            .iter()
            .map(|&(center, width)| {
                let d = hsv.hue.distance(Hue::from_degrees(center));
                // Triangular falloff: 1 at the centre, 0 beyond 2× width.
                (1.0 - d / (2.0 * width)).max(0.0)
            })
            .fold(0.0f32, f32::max);
        let sat_score = profile.saturation.closeness(hsv.saturation);
        let light_score = profile.lightness.closeness(color.luma());
        Score::blend(&[
            (Score::clamped(hue_score), 2.0),
            (Score::clamped(sat_score), 1.0),
            (Score::clamped(light_score), 1.0),
        ])
    }
}

/// A preferred band on a `[0, 1]` axis with linear falloff.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    pub center: f32,
    pub width: f32,
}

impl Band {
    fn closeness(self, x: f32) -> f32 {
        (1.0 - (x - self.center).abs() / self.width.max(1e-3)).clamp(0.0, 1.0)
    }
}

/// Everything the engine needs to know about a mood's aesthetics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoodProfile {
    /// `(hue centre in degrees, half-width in degrees)` pairs.
    pub favored_hues: &'static [(f32, f32)],
    pub saturation: Band,
    pub lightness: Band,
    /// Affinity for neutral colours, `[0, 1]`.
    pub neutral_affinity: f32,
    /// Pull on outfit formality, `[-1, 1]` (in formality levels).
    pub formality_nudge: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn energetic_prefers_red_over_grey_blue() {
        let red = Rgb::new(230, 40, 30);
        let steel = Rgb::new(90, 110, 140);
        assert!(Mood::Energetic.color_affinity(red) > Mood::Energetic.color_affinity(steel));
    }

    #[test]
    fn calm_prefers_soft_blue_over_hot_pink() {
        let soft_blue = Rgb::new(140, 180, 220);
        let hot_pink = Rgb::new(255, 20, 150);
        assert!(Mood::Calm.color_affinity(soft_blue) > Mood::Calm.color_affinity(hot_pink));
    }

    #[test]
    fn serious_loves_neutrals() {
        let black = Rgb::new(15, 15, 15);
        assert!(Mood::Serious.color_affinity(black).value() >= 0.85);
    }

    #[test]
    fn every_mood_has_profile_and_labels() {
        for mood in Mood::ALL {
            let p = mood.profile();
            assert!(!p.favored_hues.is_empty());
            assert!(!mood.label().is_empty());
            assert!(!mood.emoji().is_empty());
        }
    }
}
