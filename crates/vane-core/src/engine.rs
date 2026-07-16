//! The outfit recommendation engine.
//!
//! Pure heuristics over typed data:
//!
//! 1. **Pre-score** every garment individually (freshness, mood affinity,
//!    learned preference) and keep the best few per slot to bound the search.
//! 2. **Enumerate** structurally valid outfits — the [`OutfitBase`] enum makes
//!    "two bottoms" or "dress + trousers" unrepresentable.
//! 3. **Score** each candidate against the warmth budget, rain, colour
//!    harmony, mood, formality and wear history, with a human-readable
//!    rationale for every recommendation.

use crate::color::{Harmony, Rgb};
use crate::domain::{Formality, Garment, GarmentId, Slot, Wardrobe};
use crate::feedback::PreferenceModel;
use crate::history::{DayStamp, WearLog};
use crate::mood::Mood;
use crate::score::Score;
use crate::weather::Conditions;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Candidates kept per slot after pre-scoring (bounds the search space).
const SLOT_BEAM: usize = 7;
/// Warmth tolerance (standard deviation of the fit gaussian, in warmth units).
const WARMTH_SIGMA: f32 = 1.6;

/// The torso/legs core of an outfit. A dress cannot coexist with trousers,
/// and separates always have exactly one top and one bottom — by construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutfitBase {
    Separates { top: GarmentId, bottom: GarmentId },
    OnePiece { piece: GarmentId },
}

/// A complete outfit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Outfit {
    pub base: OutfitBase,
    pub outerwear: Option<GarmentId>,
    pub footwear: GarmentId,
    pub accessories: Vec<GarmentId>,
}

impl Outfit {
    /// Every garment id in the outfit, base first.
    pub fn garment_ids(&self) -> Vec<GarmentId> {
        let mut ids = match self.base {
            OutfitBase::Separates { top, bottom } => vec![top, bottom],
            OutfitBase::OnePiece { piece } => vec![piece],
        };
        if let Some(o) = self.outerwear {
            ids.push(o);
        }
        ids.push(self.footwear);
        ids.extend(&self.accessories);
        ids
    }
}

/// A recommendation: the outfit, its overall score, and why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoredOutfit {
    pub outfit: Outfit,
    pub score: Score,
    /// Human-readable reasons, most important first.
    pub rationale: Vec<String>,
}

/// What the user asked for today.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Request {
    /// Current weather; `None` means "ignore weather".
    pub conditions: Option<Conditions>,
    pub mood: Option<Mood>,
    /// Required dress code, if the day has one.
    pub occasion: Option<Formality>,
    /// Today, for freshness scoring against the wear log.
    pub today: DayStamp,
}

impl Request {
    pub fn new(today: DayStamp) -> Self {
        Request {
            conditions: None,
            mood: None,
            occasion: None,
            today,
        }
    }
}

/// Why no outfit could be recommended. Each variant tells the UI exactly
/// what to ask the user to add.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RecommendError {
    #[error("wardrobe has no footwear")]
    NoFootwear,
    #[error("wardrobe needs either a top and a bottom, or a one-piece (dress/jumpsuit)")]
    NoBase,
}

/// Recommend up to `max` outfits, best first.
pub fn recommend(
    wardrobe: &Wardrobe,
    request: &Request,
    log: &WearLog,
    prefs: &PreferenceModel,
    max: usize,
) -> Result<Vec<ScoredOutfit>, RecommendError> {
    let ctx = Context {
        wardrobe,
        request,
        log,
        prefs,
    };

    let tops = ctx.slot_beam(Slot::Top);
    let bottoms = ctx.slot_beam(Slot::Bottom);
    let one_pieces = ctx.slot_beam(Slot::FullBody);
    let footwear = ctx.slot_beam(Slot::Footwear);
    let outerwear = ctx.slot_beam(Slot::Outerwear);

    if footwear.is_empty() {
        return Err(RecommendError::NoFootwear);
    }
    let has_separates = !tops.is_empty() && !bottoms.is_empty();
    if !has_separates && one_pieces.is_empty() {
        return Err(RecommendError::NoBase);
    }

    let mut bases: Vec<OutfitBase> = Vec::new();
    for &(top, _) in &tops {
        for &(bottom, _) in &bottoms {
            bases.push(OutfitBase::Separates { top, bottom });
        }
    }
    for &(piece, _) in &one_pieces {
        bases.push(OutfitBase::OnePiece { piece });
    }

    // Outerwear options: always allow "none"; each candidate jacket/coat too.
    let outer_options: Vec<Option<GarmentId>> = std::iter::once(None)
        .chain(outerwear.iter().map(|&(id, _)| Some(id)))
        .collect();

    let mut scored: Vec<ScoredOutfit> = Vec::new();
    for base in &bases {
        for outer in &outer_options {
            for &(shoes, _) in &footwear {
                let mut outfit = Outfit {
                    base: *base,
                    outerwear: *outer,
                    footwear: shoes,
                    accessories: vec![],
                };
                ctx.add_cold_weather_accessories(&mut outfit);
                scored.push(ctx.score_outfit(outfit));
            }
        }
    }

    scored.sort_by(|a, b| b.score.cmp(&a.score));
    Ok(pick_diverse(scored, max))
}

/// Greedy diversity pass: don't return near-duplicates of an already picked
/// outfit (more than two shared garments) while alternatives remain.
fn pick_diverse(scored: Vec<ScoredOutfit>, max: usize) -> Vec<ScoredOutfit> {
    let mut picked: Vec<ScoredOutfit> = Vec::new();
    let mut skipped: Vec<ScoredOutfit> = Vec::new();
    for candidate in scored {
        if picked.len() >= max {
            break;
        }
        let ids = candidate.outfit.garment_ids();
        let too_similar = picked.iter().any(|p| {
            let overlap = p
                .outfit
                .garment_ids()
                .iter()
                .filter(|id| ids.contains(id))
                .count();
            overlap > 2
        });
        if too_similar {
            skipped.push(candidate);
        } else {
            picked.push(candidate);
        }
    }
    // Backfill with skipped candidates if diversity left gaps, then restore
    // the best-first ordering (a no-op unless backfill happened).
    for candidate in skipped {
        if picked.len() >= max {
            break;
        }
        picked.push(candidate);
    }
    picked.sort_by(|a, b| b.score.cmp(&a.score));
    picked
}

/// Everything the scorer needs, bundled to keep signatures sane.
struct Context<'a> {
    wardrobe: &'a Wardrobe,
    request: &'a Request,
    log: &'a WearLog,
    prefs: &'a PreferenceModel,
}

impl Context<'_> {
    /// Best `SLOT_BEAM` garments in a slot by individual merit.
    fn slot_beam(&self, slot: Slot) -> Vec<(GarmentId, Score)> {
        let mut all: Vec<(GarmentId, Score)> = self
            .wardrobe
            .in_slot(slot)
            .map(|(id, g)| (id, self.garment_merit(id, g)))
            .collect();
        all.sort_by(|a, b| b.1.cmp(&a.1));
        all.truncate(SLOT_BEAM);
        all
    }

    /// Slot-independent merit of a single garment: freshness, learned
    /// preference, mood-colour affinity, occasion proximity.
    fn garment_merit(&self, id: GarmentId, garment: &Garment) -> Score {
        let freshness = self.freshness(id);
        let preference = self.prefs.affinity_score(id);
        let mut parts = vec![(freshness, 1.0), (preference, 1.5)];
        if let Some(mood) = self.request.mood {
            if let Some(color) = garment.primary_color() {
                parts.push((mood.color_affinity(color), 1.5));
            }
        }
        if let Some(occasion) = self.request.occasion {
            let d = (garment.formality.level() - occasion.level()).abs();
            parts.push((Score::clamped(1.0 - d / 3.0), 1.5));
        }
        Score::blend(&parts)
    }

    /// 1.0 for never worn / long ago, decaying towards 0 for "worn yesterday".
    fn freshness(&self, id: GarmentId) -> Score {
        match self.log.days_since_worn(id, self.request.today) {
            None => Score::MAX,
            Some(days) => Score::clamped(1.0 - (-(days as f32) / 4.0).exp()),
        }
    }

    /// When it's cold, greedily add warm accessories until the warmth budget
    /// is roughly met.
    fn add_cold_weather_accessories(&self, outfit: &mut Outfit) {
        let Some(conditions) = self.request.conditions else {
            return;
        };
        let target = conditions.target_warmth_units();
        if target < 7.0 {
            return;
        }
        let mut current = self.outfit_warmth(outfit);
        let mut accessories: Vec<(GarmentId, Score)> = self.slot_beam(Slot::Accessory);
        accessories.sort_by(|a, b| b.1.cmp(&a.1));
        for (id, _) in accessories {
            if current >= target {
                break;
            }
            if let Some(g) = self.wardrobe.get(id) {
                outfit.accessories.push(id);
                current += g.warmth.units();
            }
        }
    }

    fn outfit_warmth(&self, outfit: &Outfit) -> f32 {
        outfit
            .garment_ids()
            .iter()
            .filter_map(|id| self.wardrobe.get(*id))
            .map(|g| g.warmth.units())
            .sum()
    }

    fn score_outfit(&self, outfit: Outfit) -> ScoredOutfit {
        let garments: Vec<(GarmentId, &Garment)> = outfit
            .garment_ids()
            .into_iter()
            .filter_map(|id| self.wardrobe.get(id).map(|g| (id, g)))
            .collect();

        let mut parts: Vec<(Score, f32)> = Vec::new();
        let mut rationale: Vec<String> = Vec::new();

        // --- Weather: warmth fit + rain protection --------------------
        if let Some(conditions) = self.request.conditions {
            let target = conditions.target_warmth_units();
            let warmth: f32 = garments.iter().map(|(_, g)| g.warmth.units()).sum();
            let gap = warmth - target;
            let fit = (-(gap * gap) / (2.0 * WARMTH_SIGMA * WARMTH_SIGMA)).exp();
            parts.push((Score::clamped(fit), 3.0));
            if fit > 0.7 {
                rationale.push(format!(
                    "Right warmth for {} (feels like {})",
                    conditions.temperature,
                    conditions.feels_like()
                ));
            } else if gap < 0.0 {
                rationale.push("May run a bit cold for today".into());
            } else {
                rationale.push("May run warm for today".into());
            }

            if conditions.wants_rain_protection() {
                let shielded = garments.iter().find(|(_, g)| g.water_resistant);
                match shielded {
                    Some((_, g)) => {
                        parts.push((Score::MAX, 2.0));
                        rationale.push(format!("Rain-ready thanks to {}", g.name));
                    }
                    None => {
                        parts.push((Score::clamped(0.15), 2.0));
                        rationale.push("No rain protection — expect to get wet".into());
                    }
                }
            }
        }

        // --- Colour harmony -------------------------------------------
        let colors: Vec<Rgb> = garments
            .iter()
            .filter_map(|(_, g)| g.primary_color())
            .collect();
        if colors.len() >= 2 {
            let mut harmony_sum = 0.0f32;
            let mut pairs = 0.0f32;
            let mut worst = Harmony::Neutral;
            for i in 0..colors.len() {
                for j in (i + 1)..colors.len() {
                    let h = Harmony::between(colors[i], colors[j]);
                    if h.score() < worst.score() {
                        worst = h;
                    }
                    harmony_sum += h.score().value();
                    pairs += 1.0;
                }
            }
            let harmony = Score::clamped(harmony_sum / pairs);
            parts.push((harmony, 2.0));
            match worst {
                Harmony::Clash => rationale.push("Colours may clash".into()),
                Harmony::Complementary => rationale.push("Bold complementary colours".into()),
                Harmony::Analogous => rationale.push("Calm, tonal colour story".into()),
                Harmony::Neutral | Harmony::Triadic => {
                    rationale.push("Colours work well together".into())
                }
            }
        }

        // --- Mood ------------------------------------------------------
        if let Some(mood) = self.request.mood {
            if !colors.is_empty() {
                let affinity = Score::blend(
                    &colors
                        .iter()
                        .map(|c| (mood.color_affinity(*c), 1.0))
                        .collect::<Vec<_>>(),
                );
                parts.push((affinity, 2.0));
                if affinity.value() > 0.6 {
                    rationale.push(format!("Suits your {} mood", mood.label().to_lowercase()));
                }
            }
            // Moods also pull formality (Serious up, Playful down).
            let nudge = mood.profile().formality_nudge;
            if nudge.abs() > 0.1 {
                let mean = mean_formality(&garments);
                let desired = (1.0 + nudge).clamp(0.0, 3.0);
                parts.push((Score::clamped(1.0 - (mean - desired).abs() / 3.0), 0.75));
            }
        }

        // --- Formality: occasion match or internal coherence ----------
        // Occasion fit is judged per garment, not on the outfit average: a
        // pair of jeans at a business meeting is not fixed by fancier shoes.
        let mean = mean_formality(&garments);
        if let Some(occasion) = self.request.occasion {
            let s = Score::blend(
                &garments
                    .iter()
                    .map(|(_, g)| {
                        let d = (g.formality.level() - occasion.level()).abs();
                        (Score::clamped(1.0 - d / 2.0), 1.0)
                    })
                    .collect::<Vec<_>>(),
            );
            parts.push((s, 2.5));
            if s.value() > 0.7 {
                rationale.push(format!(
                    "Fits a {} dress code",
                    occasion.label().to_lowercase()
                ));
            } else {
                rationale.push(format!(
                    "Not quite {} — closest your closet gets",
                    occasion.label().to_lowercase()
                ));
            }
        } else {
            let variance: f32 = garments
                .iter()
                .map(|(_, g)| (g.formality.level() - mean).powi(2))
                .sum::<f32>()
                / garments.len().max(1) as f32;
            parts.push((Score::clamped(1.0 - variance.sqrt() / 1.5), 1.0));
        }

        // --- Freshness & learned preferences ---------------------------
        let freshness = Score::blend(
            &garments
                .iter()
                .map(|(id, _)| (self.freshness(*id), 1.0))
                .collect::<Vec<_>>(),
        );
        parts.push((freshness, 1.0));
        if let Some(min_days) = garments
            .iter()
            .filter_map(|(id, _)| self.log.days_since_worn(*id, self.request.today))
            .min()
        {
            if min_days <= 1 {
                rationale.push("Includes something you wore very recently".into());
            }
        } else {
            rationale.push("All pieces are fresh".into());
        }

        let preference = Score::blend(
            &garments
                .iter()
                .map(|(id, _)| (self.prefs.affinity_score(*id), 1.0))
                .collect::<Vec<_>>(),
        );
        parts.push((preference, 1.5));
        if preference.value() > 0.62 {
            rationale.push("Built around pieces you like".into());
        }

        ScoredOutfit {
            outfit,
            score: Score::blend(&parts),
            rationale,
        }
    }
}

fn mean_formality(garments: &[(GarmentId, &Garment)]) -> f32 {
    if garments.is_empty() {
        return 0.0;
    }
    garments
        .iter()
        .map(|(_, g)| g.formality.level())
        .sum::<f32>()
        / garments.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Category, Garment};
    use crate::weather::{Celsius, Sky};

    fn base_wardrobe() -> (Wardrobe, GarmentId, GarmentId, GarmentId) {
        let mut w = Wardrobe::new();
        let tee = w.add(Garment::new(
            "White tee",
            Category::TShirt,
            vec![Rgb::new(245, 245, 245)],
        ));
        let jeans = w.add(Garment::new(
            "Blue jeans",
            Category::Jeans,
            vec![Rgb::new(40, 60, 120)],
        ));
        let shoes = w.add(Garment::new(
            "White sneakers",
            Category::Sneakers,
            vec![Rgb::new(240, 240, 240)],
        ));
        (w, tee, jeans, shoes)
    }

    fn conditions(temp: f32, sky: Sky) -> Conditions {
        Conditions {
            temperature: Celsius(temp),
            wind_kmh: 5.0,
            sky,
        }
    }

    #[test]
    fn errors_are_specific_when_wardrobe_is_incomplete() {
        let request = Request::new(DayStamp(0));
        let log = WearLog::new();
        let prefs = PreferenceModel::new();

        let mut w = Wardrobe::new();
        w.add(Garment::new("tee", Category::TShirt, vec![]));
        w.add(Garment::new("jeans", Category::Jeans, vec![]));
        assert_eq!(
            recommend(&w, &request, &log, &prefs, 3).unwrap_err(),
            RecommendError::NoFootwear
        );

        let mut w = Wardrobe::new();
        w.add(Garment::new("shoes", Category::Sneakers, vec![]));
        w.add(Garment::new("tee", Category::TShirt, vec![]));
        assert_eq!(
            recommend(&w, &request, &log, &prefs, 3).unwrap_err(),
            RecommendError::NoBase
        );
    }

    #[test]
    fn minimal_wardrobe_produces_an_outfit() {
        let (w, tee, jeans, shoes) = base_wardrobe();
        let request = Request::new(DayStamp(0));
        let out = recommend(&w, &request, &WearLog::new(), &PreferenceModel::new(), 3).unwrap();
        assert!(!out.is_empty());
        let ids = out[0].outfit.garment_ids();
        assert!(ids.contains(&tee) && ids.contains(&jeans) && ids.contains(&shoes));
        assert!(!out[0].rationale.is_empty());
    }

    #[test]
    fn cold_weather_prefers_the_coat() {
        let (mut w, ..) = base_wardrobe();
        let coat = w.add(Garment::new(
            "Wool coat",
            Category::Coat,
            vec![Rgb::new(40, 40, 40)],
        ));
        let mut request = Request::new(DayStamp(0));
        request.conditions = Some(conditions(-3.0, Sky::Clear));
        let out = recommend(&w, &request, &WearLog::new(), &PreferenceModel::new(), 1).unwrap();
        assert_eq!(
            out[0].outfit.outerwear,
            Some(coat),
            "expected the coat in {out:?}"
        );
    }

    #[test]
    fn hot_weather_skips_outerwear() {
        let (mut w, ..) = base_wardrobe();
        w.add(Garment::new(
            "Wool coat",
            Category::Coat,
            vec![Rgb::new(40, 40, 40)],
        ));
        let mut request = Request::new(DayStamp(0));
        request.conditions = Some(conditions(30.0, Sky::Clear));
        let out = recommend(&w, &request, &WearLog::new(), &PreferenceModel::new(), 1).unwrap();
        assert_eq!(out[0].outfit.outerwear, None);
    }

    #[test]
    fn rain_pulls_in_the_rain_jacket() {
        let (mut w, ..) = base_wardrobe();
        w.add(Garment::new(
            "Denim jacket",
            Category::Jacket,
            vec![Rgb::new(60, 80, 130)],
        ));
        let rain_jacket = w.add(Garment::new(
            "Rain shell",
            Category::RainJacket,
            vec![Rgb::new(200, 180, 40)],
        ));
        let mut request = Request::new(DayStamp(0));
        request.conditions = Some(conditions(12.0, Sky::Rain));
        let out = recommend(&w, &request, &WearLog::new(), &PreferenceModel::new(), 1).unwrap();
        assert_eq!(out[0].outfit.outerwear, Some(rain_jacket));
        assert!(out[0].rationale.iter().any(|r| r.contains("Rain-ready")));
    }

    #[test]
    fn deep_cold_adds_accessories() {
        let (mut w, ..) = base_wardrobe();
        w.add(Garment::new(
            "Parka",
            Category::Coat,
            vec![Rgb::new(30, 60, 40)],
        ));
        w.add(Garment::new(
            "Thick sweater",
            Category::Sweater,
            vec![Rgb::new(150, 120, 90)],
        ));
        let scarf = w.add(Garment::new(
            "Scarf",
            Category::Scarf,
            vec![Rgb::new(120, 30, 30)],
        ));
        let mut request = Request::new(DayStamp(0));
        request.conditions = Some(conditions(-12.0, Sky::Snow));
        let out = recommend(&w, &request, &WearLog::new(), &PreferenceModel::new(), 1).unwrap();
        assert!(
            out[0].outfit.accessories.contains(&scarf),
            "expected scarf in cold outfit: {out:?}"
        );
    }

    #[test]
    fn recently_worn_outfits_rank_lower() {
        let (mut w, tee, jeans, _) = base_wardrobe();
        let alt_tee = w.add(Garment::new(
            "Grey tee",
            Category::TShirt,
            vec![Rgb::new(120, 120, 120)],
        ));
        let mut log = WearLog::new();
        log.record(DayStamp(9), [tee, jeans]);
        let request = Request::new(DayStamp(10));
        let out = recommend(&w, &request, &log, &PreferenceModel::new(), 5).unwrap();
        let top_ids = out[0].outfit.garment_ids();
        assert!(top_ids.contains(&alt_tee), "fresh tee should win: {out:?}");
    }

    #[test]
    fn disliked_garments_fade_out() {
        let (mut w, tee, ..) = base_wardrobe();
        let alt = w.add(Garment::new(
            "Green tee",
            Category::TShirt,
            vec![Rgb::new(60, 160, 90)],
        ));
        let mut prefs = PreferenceModel::new();
        for _ in 0..6 {
            prefs.learn([tee], crate::feedback::Reaction::Dislike);
        }
        let request = Request::new(DayStamp(0));
        let out = recommend(&w, &request, &WearLog::new(), &prefs, 1).unwrap();
        assert!(out[0].outfit.garment_ids().contains(&alt));
    }

    #[test]
    fn occasion_pulls_formal_pieces() {
        let (mut w, ..) = base_wardrobe();
        let shirt = w.add(Garment::new(
            "Oxford shirt",
            Category::Shirt,
            vec![Rgb::new(200, 210, 230)],
        ));
        let slacks = w.add(Garment::new(
            "Slacks",
            Category::Trousers,
            vec![Rgb::new(50, 50, 60)],
        ));
        let derbies = w.add(Garment::new(
            "Derbies",
            Category::DressShoes,
            vec![Rgb::new(60, 40, 25)],
        ));
        let mut request = Request::new(DayStamp(0));
        request.occasion = Some(Formality::Business);
        let out = recommend(&w, &request, &WearLog::new(), &PreferenceModel::new(), 1).unwrap();
        let ids = out[0].outfit.garment_ids();
        assert!(
            ids.contains(&shirt) && ids.contains(&slacks) && ids.contains(&derbies),
            "expected formal outfit, got {out:?}"
        );
    }

    #[test]
    fn results_are_diverse() {
        let (mut w, ..) = base_wardrobe();
        w.add(Garment::new(
            "Black tee",
            Category::TShirt,
            vec![Rgb::new(20, 20, 20)],
        ));
        w.add(Garment::new(
            "Chinos",
            Category::Trousers,
            vec![Rgb::new(190, 170, 140)],
        ));
        w.add(Garment::new(
            "Boots",
            Category::Boots,
            vec![Rgb::new(80, 50, 30)],
        ));
        let request = Request::new(DayStamp(0));
        let out = recommend(&w, &request, &WearLog::new(), &PreferenceModel::new(), 3).unwrap();
        assert!(out.len() >= 2);
        let a = out[0].outfit.garment_ids();
        let b = out[1].outfit.garment_ids();
        let overlap = a.iter().filter(|id| b.contains(id)).count();
        assert!(overlap <= 2, "top two outfits too similar: {out:?}");
    }

    #[test]
    fn scores_are_ordered() {
        let (mut w, ..) = base_wardrobe();
        w.add(Garment::new(
            "Black tee",
            Category::TShirt,
            vec![Rgb::new(20, 20, 20)],
        ));
        w.add(Garment::new(
            "Boots",
            Category::Boots,
            vec![Rgb::new(80, 50, 30)],
        ));
        let request = Request::new(DayStamp(0));
        let out = recommend(&w, &request, &WearLog::new(), &PreferenceModel::new(), 5).unwrap();
        for pair in out.windows(2) {
            assert!(pair[0].score >= pair[1].score);
        }
    }
}
