//! Classical computer vision for garment photos.
//!
//! Pipeline: decode → downsample → drop probable background pixels (corner
//! colour heuristic) → k-means colour clustering (Lloyd's algorithm) →
//! dominant palette + a fixed-size feature vector for the k-NN classifier.
//!
//! Everything is deterministic (seeded k-means) so the same photo always
//! yields the same analysis.

use crate::classify::{Features, FEATURE_DIM};
use crate::color::Rgb;
use crate::score::Score;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Longest edge after downsampling; keeps k-means fast even on phone photos.
const ANALYSIS_EDGE: u32 = 96;
/// Number of k-means clusters.
const K: usize = 5;
/// Lloyd iterations; converges long before this on 96×96 inputs.
const MAX_ITERS: usize = 24;
/// Hue histogram resolution (30° buckets).
pub const HUE_BINS: usize = 12;

#[derive(Debug, Error)]
pub enum VisionError {
    #[error("could not decode image: {0}")]
    Decode(#[from] image::ImageError),
    #[error("image contains no analysable pixels")]
    Empty,
}

/// One dominant colour and the share of foreground pixels it covers.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PaletteEntry {
    pub color: Rgb,
    /// Fraction of foreground pixels in this cluster, in `[0, 1]`.
    pub weight: f32,
}

/// Result of analysing one garment photo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageAnalysis {
    /// Dominant colours, heaviest first. Never empty.
    pub palette: Vec<PaletteEntry>,
    /// Mean saturation of foreground pixels, `[0, 1]`.
    pub saturation: f32,
    /// Mean lightness of foreground pixels, `[0, 1]`.
    pub lightness: f32,
    /// Fixed-size feature vector for the k-NN classifier.
    pub features: Features,
}

impl ImageAnalysis {
    /// The dominant colours as plain RGB, heaviest first (max 3).
    pub fn dominant_colors(&self) -> Vec<Rgb> {
        self.palette.iter().take(3).map(|p| p.color).collect()
    }
}

/// Analyse an encoded image (PNG/JPEG/WebP bytes).
pub fn analyze_image(bytes: &[u8]) -> Result<ImageAnalysis, VisionError> {
    let img = image::load_from_memory(bytes)?;
    let img = img.thumbnail(ANALYSIS_EDGE, ANALYSIS_EDGE).to_rgba8();
    let pixels: Vec<Rgb> = img
        .pixels()
        .filter(|p| p.0[3] > 32) // ignore transparent pixels
        .map(|p| Rgb::new(p.0[0], p.0[1], p.0[2]))
        .collect();
    analyze_pixels(&pixels, img.width() as usize, img.height() as usize)
}

/// Analyse raw pixels (row-major). Exposed for tests and for platforms that
/// already hold decoded bitmaps.
pub fn analyze_pixels(
    pixels: &[Rgb],
    width: usize,
    height: usize,
) -> Result<ImageAnalysis, VisionError> {
    if pixels.is_empty() {
        return Err(VisionError::Empty);
    }
    let foreground = strip_background(pixels, width, height);
    let subject: &[Rgb] = if foreground.len() >= pixels.len() / 20 {
        &foreground
    } else {
        pixels
    };

    let palette = kmeans_palette(subject);
    let (sat_sum, light_sum) = subject.iter().fold((0.0f32, 0.0f32), |(s, l), c| {
        let hsv = c.to_hsv();
        (s + hsv.saturation, l + c.luma())
    });
    let n = subject.len() as f32;
    let saturation = sat_sum / n;
    let lightness = light_sum / n;
    let features = feature_vector(subject, saturation, lightness);

    Ok(ImageAnalysis {
        palette,
        saturation,
        lightness,
        features,
    })
}

/// Background-removal heuristic: garment photos are usually shot against a
/// plain backdrop, so the average of the four corner patches approximates the
/// background colour. Pixels close to it are dropped. If that would delete
/// almost everything (flat-lay of a garment the same colour as the wall), the
/// caller falls back to the full frame.
fn strip_background(pixels: &[Rgb], width: usize, height: usize) -> Vec<Rgb> {
    if width < 8 || height < 8 || pixels.len() < width * height {
        return pixels.to_vec();
    }
    let patch = (width.min(height) / 10).max(2);
    let mut corner = [0.0f32; 3];
    let mut count = 0.0f32;
    for &(cx, cy) in &[
        (0, 0),
        (width - patch, 0),
        (0, height - patch),
        (width - patch, height - patch),
    ] {
        for y in cy..cy + patch {
            for x in cx..cx + patch {
                let p = pixels[y * width + x];
                corner[0] += p.r as f32;
                corner[1] += p.g as f32;
                corner[2] += p.b as f32;
                count += 1.0;
            }
        }
    }
    let bg = Rgb::new(
        (corner[0] / count) as u8,
        (corner[1] / count) as u8,
        (corner[2] / count) as u8,
    );
    // Threshold chosen empirically: generous enough to absorb backdrop
    // shadows, tight enough to keep pastel garments on white backgrounds.
    const BG_DIST_SQ: f32 = 5200.0;
    pixels
        .iter()
        .copied()
        .filter(|p| p.distance_sq(bg) > BG_DIST_SQ)
        .collect()
}

/// Deterministic k-means (Lloyd's algorithm) over RGB, k-means++-style
/// farthest-point seeding without randomness.
fn kmeans_palette(pixels: &[Rgb]) -> Vec<PaletteEntry> {
    let k = K.min(pixels.len());
    let mut centroids: Vec<[f32; 3]> = Vec::with_capacity(k);
    centroids.push(to_f(pixels[0]));
    while centroids.len() < k {
        // Farthest-point seeding: pick the pixel furthest from all centroids.
        let far = pixels
            .iter()
            .max_by(|a, b| {
                min_dist(**a, &centroids)
                    .partial_cmp(&min_dist(**b, &centroids))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .copied()
            .unwrap_or(pixels[0]);
        centroids.push(to_f(far));
    }

    let mut assignment = vec![0usize; pixels.len()];
    for _ in 0..MAX_ITERS {
        let mut moved = false;
        for (i, p) in pixels.iter().enumerate() {
            let nearest = nearest_centroid(*p, &centroids);
            if assignment[i] != nearest {
                assignment[i] = nearest;
                moved = true;
            }
        }
        let mut sums = vec![[0.0f32; 4]; centroids.len()];
        for (i, p) in pixels.iter().enumerate() {
            let s = &mut sums[assignment[i]];
            s[0] += p.r as f32;
            s[1] += p.g as f32;
            s[2] += p.b as f32;
            s[3] += 1.0;
        }
        for (c, s) in centroids.iter_mut().zip(&sums) {
            if s[3] > 0.0 {
                *c = [s[0] / s[3], s[1] / s[3], s[2] / s[3]];
            }
        }
        if !moved {
            break;
        }
    }

    let mut counts = vec![0usize; centroids.len()];
    for &a in &assignment {
        counts[a] += 1;
    }
    let total = pixels.len() as f32;
    let mut entries: Vec<PaletteEntry> = centroids
        .iter()
        .zip(&counts)
        .filter(|(_, &n)| n > 0)
        .map(|(c, &n)| PaletteEntry {
            color: Rgb::new(c[0] as u8, c[1] as u8, c[2] as u8),
            weight: n as f32 / total,
        })
        .collect();
    entries.sort_by(|a, b| {
        b.weight
            .partial_cmp(&a.weight)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    entries
}

fn to_f(p: Rgb) -> [f32; 3] {
    [p.r as f32, p.g as f32, p.b as f32]
}

fn dist_sq(p: Rgb, c: &[f32; 3]) -> f32 {
    let dr = p.r as f32 - c[0];
    let dg = p.g as f32 - c[1];
    let db = p.b as f32 - c[2];
    dr * dr + dg * dg + db * db
}

fn min_dist(p: Rgb, centroids: &[[f32; 3]]) -> f32 {
    centroids
        .iter()
        .map(|c| dist_sq(p, c))
        .fold(f32::INFINITY, f32::min)
}

fn nearest_centroid(p: Rgb, centroids: &[[f32; 3]]) -> usize {
    let mut best = 0;
    let mut best_d = f32::INFINITY;
    for (i, c) in centroids.iter().enumerate() {
        let d = dist_sq(p, c);
        if d < best_d {
            best_d = d;
            best = i;
        }
    }
    best
}

/// Build the fixed-size feature vector: a saturation-weighted hue histogram
/// (12 × 30° bins) plus mean saturation, mean lightness, neutral-pixel share
/// and lightness spread. All components are in `[0, 1]`, so no single
/// dimension dominates the k-NN distance.
fn feature_vector(pixels: &[Rgb], saturation: f32, lightness: f32) -> Features {
    let mut v = [0.0f32; FEATURE_DIM];
    let mut hue_weight = 0.0f32;
    let mut neutral = 0.0f32;
    let mut light_sq = 0.0f32;
    for p in pixels {
        let hsv = p.to_hsv();
        let bin = ((hsv.hue.degrees() / 30.0) as usize).min(HUE_BINS - 1);
        v[bin] += hsv.saturation;
        hue_weight += hsv.saturation;
        if p.is_neutral() {
            neutral += 1.0;
        }
        let l = p.luma();
        light_sq += (l - lightness) * (l - lightness);
    }
    if hue_weight > f32::EPSILON {
        for bin in v.iter_mut().take(HUE_BINS) {
            *bin /= hue_weight;
        }
    }
    let n = pixels.len() as f32;
    v[HUE_BINS] = saturation;
    v[HUE_BINS + 1] = lightness;
    v[HUE_BINS + 2] = neutral / n;
    v[HUE_BINS + 3] = (light_sq / n).sqrt().min(1.0);
    Features::new(v)
}

/// How confident we are that the analysis found a real garment (vs. an
/// empty/uniform frame): more palette spread ⇒ more signal.
pub fn palette_confidence(analysis: &ImageAnalysis) -> Score {
    let spread = analysis
        .palette
        .first()
        .map(|top| 1.0 - top.weight)
        .unwrap_or(0.0);
    Score::clamped(0.4 + spread)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(color: Rgb, w: usize, h: usize) -> Vec<Rgb> {
        vec![color; w * h]
    }

    #[test]
    fn flat_image_yields_single_dominant_color() {
        let red = Rgb::new(200, 30, 30);
        let a = analyze_pixels(&flat(red, 32, 32), 32, 32).unwrap();
        let top = a.palette[0];
        assert!(top.weight > 0.99);
        assert!(top.color.distance_sq(red) < 100.0);
    }

    #[test]
    fn background_is_stripped() {
        // White backdrop with a centred blue square "garment".
        let w = 40;
        let h = 40;
        let mut px = flat(Rgb::new(250, 250, 250), w, h);
        for y in 10..30 {
            for x in 10..30 {
                px[y * w + x] = Rgb::new(20, 40, 180);
            }
        }
        let a = analyze_pixels(&px, w, h).unwrap();
        let top = a.palette[0].color;
        assert!(
            top.distance_sq(Rgb::new(20, 40, 180)) < 400.0,
            "expected blue dominant, got {top:?}"
        );
    }

    #[test]
    fn analysis_is_deterministic() {
        let w = 24;
        let h = 24;
        let px: Vec<Rgb> = (0..w * h)
            .map(|i| Rgb::new((i % 251) as u8, (i * 7 % 251) as u8, (i * 13 % 251) as u8))
            .collect();
        let a = analyze_pixels(&px, w, h).unwrap();
        let b = analyze_pixels(&px, w, h).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn empty_input_is_an_error() {
        assert!(matches!(analyze_pixels(&[], 0, 0), Err(VisionError::Empty)));
    }

    #[test]
    fn feature_vector_is_bounded() {
        let px = flat(Rgb::new(10, 200, 90), 16, 16);
        let a = analyze_pixels(&px, 16, 16).unwrap();
        for &x in a.features.as_slice() {
            assert!((0.0..=1.0).contains(&x), "feature out of range: {x}");
        }
    }

    #[test]
    fn decodes_real_png_bytes() {
        // 1×1 red PNG.
        let mut buf = Vec::new();
        let img = image::RgbaImage::from_pixel(8, 8, image::Rgba([200, 30, 30, 255]));
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .unwrap();
        let a = analyze_image(&buf).unwrap();
        assert!(a.palette[0].color.distance_sq(Rgb::new(200, 30, 30)) < 100.0);
    }
}
