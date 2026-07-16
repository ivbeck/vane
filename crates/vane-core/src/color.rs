//! Colour math: sRGB ⇄ HSV, perceptual-ish distance, and the colour-harmony
//! heuristics (neutral, analogous, complementary, triadic) the outfit engine
//! uses to judge whether two garments go together.

use crate::score::Score;
use serde::{Deserialize, Serialize};

/// An sRGB colour, 8 bits per channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Rgb { r, g, b }
    }

    pub fn to_hsv(self) -> Hsv {
        let r = self.r as f32 / 255.0;
        let g = self.g as f32 / 255.0;
        let b = self.b as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;

        let hue = if delta < f32::EPSILON {
            0.0
        } else if (max - r).abs() < f32::EPSILON {
            60.0 * (((g - b) / delta).rem_euclid(6.0))
        } else if (max - g).abs() < f32::EPSILON {
            60.0 * ((b - r) / delta + 2.0)
        } else {
            60.0 * ((r - g) / delta + 4.0)
        };
        let saturation = if max <= f32::EPSILON {
            0.0
        } else {
            delta / max
        };
        Hsv {
            hue: Hue::from_degrees(hue),
            saturation,
            value: max,
        }
    }

    pub fn css_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// Squared distance in a red-weighted RGB space ("redmean"), a cheap but
    /// decent stand-in for perceptual distance. Range roughly `[0, 585225]`.
    pub fn distance_sq(self, other: Rgb) -> f32 {
        let rmean = (self.r as f32 + other.r as f32) / 2.0;
        let dr = self.r as f32 - other.r as f32;
        let dg = self.g as f32 - other.g as f32;
        let db = self.b as f32 - other.b as f32;
        (2.0 + rmean / 256.0) * dr * dr + 4.0 * dg * dg + (2.0 + (255.0 - rmean) / 256.0) * db * db
    }

    /// Perceived lightness in `[0, 1]` (Rec. 601 luma).
    pub fn luma(self) -> f32 {
        (0.299 * self.r as f32 + 0.587 * self.g as f32 + 0.114 * self.b as f32) / 255.0
    }

    /// A colour that goes with anything: black, white, greys, washed-out
    /// tones — plus dark navy/denim blues, which fashion treats as neutrals.
    pub fn is_neutral(self) -> bool {
        let hsv = self.to_hsv();
        if hsv.saturation < 0.18 || hsv.value < 0.16 || (hsv.value > 0.92 && hsv.saturation < 0.28)
        {
            return true;
        }
        (200.0..=260.0).contains(&hsv.hue.degrees()) && hsv.saturation < 0.75 && hsv.value < 0.6
    }
}

/// A hue angle, always normalised to `[0, 360)` degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(from = "f32", into = "f32")]
pub struct Hue(f32);

impl Hue {
    pub fn from_degrees(deg: f32) -> Self {
        if deg.is_nan() {
            Hue(0.0)
        } else {
            Hue(deg.rem_euclid(360.0))
        }
    }

    pub fn degrees(self) -> f32 {
        self.0
    }

    /// Shortest angular distance to another hue, in `[0, 180]` degrees.
    pub fn distance(self, other: Hue) -> f32 {
        let diff = (self.0 - other.0).abs();
        diff.min(360.0 - diff)
    }
}

impl From<f32> for Hue {
    fn from(deg: f32) -> Self {
        Hue::from_degrees(deg)
    }
}

impl From<Hue> for f32 {
    fn from(h: Hue) -> f32 {
        h.0
    }
}

/// Hue/saturation/value with `saturation` and `value` in `[0, 1]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Hsv {
    pub hue: Hue,
    pub saturation: f32,
    pub value: f32,
}

/// The classical colour-wheel relationship between two hues.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Harmony {
    /// At least one side is neutral — always safe.
    Neutral,
    /// Hues within ~40°: calm, tonal.
    Analogous,
    /// Hues ~180° apart: high-energy contrast.
    Complementary,
    /// Hues ~120° apart.
    Triadic,
    /// None of the above — likely to clash.
    Clash,
}

impl Harmony {
    /// Classify the relationship between two concrete colours.
    pub fn between(a: Rgb, b: Rgb) -> Harmony {
        if a.is_neutral() || b.is_neutral() {
            return Harmony::Neutral;
        }
        let d = a.to_hsv().hue.distance(b.to_hsv().hue);
        if d <= 40.0 {
            Harmony::Analogous
        } else if (d - 180.0).abs() <= 25.0 {
            Harmony::Complementary
        } else if (d - 120.0).abs() <= 20.0 {
            Harmony::Triadic
        } else {
            Harmony::Clash
        }
    }

    /// How pleasing this pairing is, as a score.
    pub fn score(self) -> Score {
        Score::clamped(match self {
            Harmony::Neutral => 0.85,
            Harmony::Analogous => 0.9,
            Harmony::Complementary => 0.8,
            Harmony::Triadic => 0.7,
            Harmony::Clash => 0.25,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_roundtrip_primaries() {
        assert!((Rgb::new(255, 0, 0).to_hsv().hue.degrees() - 0.0).abs() < 0.5);
        assert!((Rgb::new(0, 255, 0).to_hsv().hue.degrees() - 120.0).abs() < 0.5);
        assert!((Rgb::new(0, 0, 255).to_hsv().hue.degrees() - 240.0).abs() < 0.5);
    }

    #[test]
    fn hue_wraps_and_measures_shortest_arc() {
        assert_eq!(Hue::from_degrees(-30.0).degrees(), 330.0);
        assert_eq!(Hue::from_degrees(370.0).degrees(), 10.0);
        assert!((Hue::from_degrees(350.0).distance(Hue::from_degrees(10.0)) - 20.0).abs() < 1e-4);
    }

    #[test]
    fn neutrals_are_detected() {
        assert!(Rgb::new(20, 20, 20).is_neutral()); // black
        assert!(Rgb::new(245, 245, 245).is_neutral()); // white
        assert!(Rgb::new(128, 128, 128).is_neutral()); // grey
        assert!(!Rgb::new(220, 40, 40).is_neutral()); // red
    }

    #[test]
    fn harmony_classification() {
        let red = Rgb::new(220, 30, 30);
        let orange = Rgb::new(230, 130, 30);
        let teal = Rgb::new(20, 200, 200);
        let black = Rgb::new(10, 10, 10);
        assert_eq!(Harmony::between(red, black), Harmony::Neutral);
        assert_eq!(Harmony::between(red, orange), Harmony::Analogous);
        assert_eq!(Harmony::between(red, teal), Harmony::Complementary);
        assert!(Harmony::between(red, teal).score() > Harmony::Clash.score());
    }
}
