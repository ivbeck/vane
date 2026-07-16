//! # vane-core
//!
//! Platform-independent heart of Vane, the wardrobe assistant.
//!
//! Everything in this crate is pure, deterministic Rust: no network, no
//! filesystem, no LLMs. Recommendations come from classical machine learning
//! (k-means colour clustering, a k-nearest-neighbour classifier trained on the
//! user's own wardrobe) combined with transparent heuristics (colour-harmony
//! rules, warmth budgeting against the weather, mood/colour psychology).
//!
//! The crate leans on the type system to make invalid states
//! unrepresentable:
//!
//! * [`score::Score`] is always inside `[0, 1]`.
//! * [`domain::Warmth`] and [`domain::Formality`] are closed enums, not magic
//!   numbers.
//! * An [`engine::Outfit`] cannot contain two bottoms or a dress plus
//!   trousers — the shape is encoded in [`engine::OutfitBase`].
//! * Weather temperatures are [`weather::Celsius`], never bare floats.

pub mod classify;
pub mod color;
pub mod domain;
pub mod engine;
pub mod feedback;
pub mod history;
pub mod mood;
pub mod score;
pub mod vision;
pub mod weather;

pub use classify::KnnClassifier;
pub use color::Rgb;
pub use domain::{Category, Formality, Garment, GarmentId, Slot, Wardrobe, Warmth};
pub use engine::{recommend, Outfit, OutfitBase, Request, ScoredOutfit};
pub use feedback::PreferenceModel;
pub use history::{DayStamp, WearLog};
pub use mood::Mood;
pub use score::Score;
pub use vision::{analyze_image, ImageAnalysis};
pub use weather::{Celsius, Conditions, Sky};
