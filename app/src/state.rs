//! Application state: everything the app persists, serialised as one JSON
//! document via the platform storage shim.

use crate::platform;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use vane_core::{GarmentId, PreferenceModel, Wardrobe, WearLog};

/// A named place with coordinates, for the weather lookup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
}

/// The whole persisted state of the app.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AppState {
    pub wardrobe: Wardrobe,
    pub log: WearLog,
    pub prefs: PreferenceModel,
    /// Small JPEG thumbnails as data URLs, keyed by garment id.
    pub photos: BTreeMap<u64, String>,
    pub location: Option<Place>,
}

impl AppState {
    /// Load from platform storage; corrupt or missing state starts fresh.
    pub fn load() -> AppState {
        platform::load()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default()
    }

    pub fn persist(&self) {
        if let Ok(json) = serde_json::to_string(self) {
            platform::save(&json);
        }
    }

    pub fn photo_for(&self, id: GarmentId) -> Option<&String> {
        self.photos.get(&id.raw())
    }

    /// Remove a garment and every reference to it (photo, log, preferences).
    pub fn remove_garment(&mut self, id: GarmentId) {
        self.wardrobe.remove(id);
        self.photos.remove(&id.raw());
        let wardrobe = &self.wardrobe;
        self.log.retain_known(|g| wardrobe.get(g).is_some());
        self.prefs.retain_known(|g| wardrobe.get(g).is_some());
    }
}
