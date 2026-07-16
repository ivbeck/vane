//! The wardrobe domain model: garments, their categories, and the closed
//! scales (warmth, formality) the engine reasons about.

use crate::color::Rgb;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Opaque, stable identifier for a garment. Never reused within a wardrobe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct GarmentId(u64);

impl GarmentId {
    pub fn raw(self) -> u64 {
        self.0
    }
}

/// The role a garment plays inside an outfit. Exactly one slot per category,
/// which is what lets [`crate::engine::OutfitBase`] rule out nonsense outfits
/// at the type level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Slot {
    /// Worn on the torso as the visible base layer.
    Top,
    /// Worn over the top: jackets, coats, cardigans.
    Outerwear,
    /// Trousers, skirts, shorts…
    Bottom,
    /// Covers top *and* bottom: dresses, jumpsuits.
    FullBody,
    Footwear,
    /// Scarves, hats, gloves.
    Accessory,
}

/// Concrete garment kinds. Adding one forces you (via exhaustive matches) to
/// decide its slot, default warmth and default formality — the compiler keeps
/// the heuristics complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Category {
    TShirt,
    Shirt,
    Blouse,
    Sweater,
    Hoodie,
    Cardigan,
    Jacket,
    Coat,
    RainJacket,
    Jeans,
    Trousers,
    Shorts,
    Skirt,
    Leggings,
    Dress,
    Jumpsuit,
    Sneakers,
    Boots,
    Sandals,
    DressShoes,
    Scarf,
    Beanie,
    Gloves,
}

impl Category {
    pub const ALL: [Category; 23] = [
        Category::TShirt,
        Category::Shirt,
        Category::Blouse,
        Category::Sweater,
        Category::Hoodie,
        Category::Cardigan,
        Category::Jacket,
        Category::Coat,
        Category::RainJacket,
        Category::Jeans,
        Category::Trousers,
        Category::Shorts,
        Category::Skirt,
        Category::Leggings,
        Category::Dress,
        Category::Jumpsuit,
        Category::Sneakers,
        Category::Boots,
        Category::Sandals,
        Category::DressShoes,
        Category::Scarf,
        Category::Beanie,
        Category::Gloves,
    ];

    pub fn slot(self) -> Slot {
        use Category::*;
        match self {
            TShirt | Shirt | Blouse | Sweater | Hoodie => Slot::Top,
            Cardigan | Jacket | Coat | RainJacket => Slot::Outerwear,
            Jeans | Trousers | Shorts | Skirt | Leggings => Slot::Bottom,
            Dress | Jumpsuit => Slot::FullBody,
            Sneakers | Boots | Sandals | DressShoes => Slot::Footwear,
            Scarf | Beanie | Gloves => Slot::Accessory,
        }
    }

    /// Sensible default warmth for the category; the user can override per
    /// garment (a summer dress vs. a knit dress).
    pub fn default_warmth(self) -> Warmth {
        use Category::*;
        match self {
            TShirt | Shorts | Sandals | Blouse | Skirt => Warmth::Light,
            Shirt | Jeans | Trousers | Leggings | Dress | Jumpsuit | Sneakers | DressShoes
            | RainJacket => Warmth::Mild, // a rain shell keeps water out, not cold
            Sweater | Hoodie | Cardigan | Jacket | Boots | Scarf => Warmth::Warm,
            Coat | Beanie | Gloves => Warmth::Toasty,
        }
    }

    pub fn default_formality(self) -> Formality {
        use Category::*;
        match self {
            Hoodie | Shorts | Sneakers | Sandals | Leggings | Beanie => Formality::Casual,
            TShirt | Jeans | RainJacket | Gloves | Scarf | Cardigan | Sweater | Boots
            | Jumpsuit | Jacket => Formality::SmartCasual,
            Shirt | Blouse | Trousers | Skirt | Dress | Coat => Formality::Business,
            DressShoes => Formality::Formal,
        }
    }

    /// Whether this category keeps rain out by default.
    pub fn default_water_resistant(self) -> bool {
        matches!(self, Category::RainJacket | Category::Boots)
    }

    pub fn label(self) -> &'static str {
        use Category::*;
        match self {
            TShirt => "T-shirt",
            Shirt => "Shirt",
            Blouse => "Blouse",
            Sweater => "Sweater",
            Hoodie => "Hoodie",
            Cardigan => "Cardigan",
            Jacket => "Jacket",
            Coat => "Coat",
            RainJacket => "Rain jacket",
            Jeans => "Jeans",
            Trousers => "Trousers",
            Shorts => "Shorts",
            Skirt => "Skirt",
            Leggings => "Leggings",
            Dress => "Dress",
            Jumpsuit => "Jumpsuit",
            Sneakers => "Sneakers",
            Boots => "Boots",
            Sandals => "Sandals",
            DressShoes => "Dress shoes",
            Scarf => "Scarf",
            Beanie => "Beanie",
            Gloves => "Gloves",
        }
    }
}

/// How much a garment insulates, as a closed five-step scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Warmth {
    /// Adds essentially nothing (sandals, jewellery).
    None,
    /// Breezy summer wear.
    Light,
    /// Everyday transitional wear.
    Mild,
    /// Proper knitwear / lined layers.
    Warm,
    /// Winter-grade insulation.
    Toasty,
}

impl Warmth {
    pub const ALL: [Warmth; 5] = [
        Warmth::None,
        Warmth::Light,
        Warmth::Mild,
        Warmth::Warm,
        Warmth::Toasty,
    ];

    /// Contribution to an outfit's warmth budget.
    pub fn units(self) -> f32 {
        match self {
            Warmth::None => 0.0,
            Warmth::Light => 1.0,
            Warmth::Mild => 2.0,
            Warmth::Warm => 3.0,
            Warmth::Toasty => 4.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Warmth::None => "None",
            Warmth::Light => "Light",
            Warmth::Mild => "Mild",
            Warmth::Warm => "Warm",
            Warmth::Toasty => "Toasty",
        }
    }
}

/// Dress code, ordered from most relaxed to most formal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Formality {
    Casual,
    SmartCasual,
    Business,
    Formal,
}

impl Formality {
    pub const ALL: [Formality; 4] = [
        Formality::Casual,
        Formality::SmartCasual,
        Formality::Business,
        Formality::Formal,
    ];

    pub fn level(self) -> f32 {
        match self {
            Formality::Casual => 0.0,
            Formality::SmartCasual => 1.0,
            Formality::Business => 2.0,
            Formality::Formal => 3.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Formality::Casual => "Casual",
            Formality::SmartCasual => "Smart casual",
            Formality::Business => "Business",
            Formality::Formal => "Formal",
        }
    }
}

/// One piece of clothing in the wardrobe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Garment {
    pub name: String,
    pub category: Category,
    /// Dominant colours, most prominent first. Extracted from a photo by
    /// [`crate::vision::analyze_image`] or picked manually.
    pub colors: Vec<Rgb>,
    pub warmth: Warmth,
    pub formality: Formality,
    pub water_resistant: bool,
    /// Feature vector from the photo, kept so the garment can serve as a
    /// k-NN training example for future photos.
    pub features: Option<crate::classify::Features>,
    /// Optional key into the app's image store (the core never touches bytes).
    pub photo: Option<String>,
}

impl Garment {
    /// A garment with category defaults for everything but name and colours.
    pub fn new(name: impl Into<String>, category: Category, colors: Vec<Rgb>) -> Self {
        Garment {
            name: name.into(),
            category,
            colors,
            warmth: category.default_warmth(),
            formality: category.default_formality(),
            water_resistant: category.default_water_resistant(),
            features: None,
            photo: None,
        }
    }

    /// The most prominent colour, if any was recorded.
    pub fn primary_color(&self) -> Option<Rgb> {
        self.colors.first().copied()
    }
}

/// The user's wardrobe: an id-addressed collection of garments.
///
/// Ids are handed out by [`Wardrobe::add`] and never reused, so dangling
/// references in history/preferences stay detectable rather than silently
/// pointing at a different garment.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Wardrobe {
    next_id: u64,
    garments: BTreeMap<GarmentId, Garment>,
}

impl Wardrobe {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, garment: Garment) -> GarmentId {
        let id = GarmentId(self.next_id);
        self.next_id += 1;
        self.garments.insert(id, garment);
        id
    }

    pub fn remove(&mut self, id: GarmentId) -> Option<Garment> {
        self.garments.remove(&id)
    }

    pub fn get(&self, id: GarmentId) -> Option<&Garment> {
        self.garments.get(&id)
    }

    pub fn get_mut(&mut self, id: GarmentId) -> Option<&mut Garment> {
        self.garments.get_mut(&id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (GarmentId, &Garment)> {
        self.garments.iter().map(|(id, g)| (*id, g))
    }

    pub fn len(&self) -> usize {
        self.garments.len()
    }

    pub fn is_empty(&self) -> bool {
        self.garments.is_empty()
    }

    /// All garments occupying a given slot.
    pub fn in_slot(&self, slot: Slot) -> impl Iterator<Item = (GarmentId, &Garment)> {
        self.iter().filter(move |(_, g)| g.category.slot() == slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_never_reused() {
        let mut w = Wardrobe::new();
        let a = w.add(Garment::new("A", Category::TShirt, vec![]));
        w.remove(a);
        let b = w.add(Garment::new("B", Category::TShirt, vec![]));
        assert_ne!(a, b);
        assert!(w.get(a).is_none());
    }

    #[test]
    fn every_category_has_a_slot_and_defaults() {
        for cat in Category::ALL {
            // Merely calling these proves the matches are exhaustive and
            // don't panic; the assertions pin a couple of invariants.
            let g = Garment::new("x", cat, vec![]);
            assert_eq!(g.warmth, cat.default_warmth());
            assert!(!cat.label().is_empty());
            let _ = cat.slot();
        }
    }

    #[test]
    fn wardrobe_serde_roundtrip() {
        let mut w = Wardrobe::new();
        w.add(Garment::new(
            "Blue tee",
            Category::TShirt,
            vec![Rgb::new(30, 60, 200)],
        ));
        let json = serde_json::to_string(&w).unwrap();
        let back: Wardrobe = serde_json::from_str(&json).unwrap();
        assert_eq!(w, back);
    }
}
