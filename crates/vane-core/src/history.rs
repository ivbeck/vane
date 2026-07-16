//! Wear history: which garments were worn on which day.
//!
//! Days are [`DayStamp`]s (days since the Unix epoch) rather than a datetime
//! type, which keeps the core clock-free — the app layer computes "today"
//! from whatever clock the platform provides.

use crate::domain::GarmentId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A calendar day as whole days since 1970-01-01 (UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DayStamp(pub i64);

impl DayStamp {
    /// Build from a Unix timestamp in seconds.
    pub fn from_unix_seconds(secs: i64) -> Self {
        DayStamp(secs.div_euclid(86_400))
    }

    /// Whole days between `self` and a later day (clamped at 0).
    pub fn days_until(self, later: DayStamp) -> u32 {
        (later.0 - self.0).max(0) as u32
    }
}

/// Log of worn outfits keyed by day.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WearLog {
    entries: BTreeMap<DayStamp, Vec<GarmentId>>,
}

impl WearLog {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record garments worn on `day` (merges with anything already logged).
    pub fn record(&mut self, day: DayStamp, garments: impl IntoIterator<Item = GarmentId>) {
        let entry = self.entries.entry(day).or_default();
        for id in garments {
            if !entry.contains(&id) {
                entry.push(id);
            }
        }
    }

    /// Days since `id` was last worn, relative to `today`.
    /// `None` = never worn.
    pub fn days_since_worn(&self, id: GarmentId, today: DayStamp) -> Option<u32> {
        self.entries
            .iter()
            .rev()
            .find(|(day, ids)| **day <= today && ids.contains(&id))
            .map(|(day, _)| day.days_until(today))
    }

    /// Total number of times `id` appears in the log.
    pub fn wear_count(&self, id: GarmentId) -> usize {
        self.entries
            .values()
            .filter(|ids| ids.contains(&id))
            .count()
    }

    /// Iterate entries, oldest first.
    pub fn iter(&self) -> impl Iterator<Item = (DayStamp, &[GarmentId])> {
        self.entries.iter().map(|(d, ids)| (*d, ids.as_slice()))
    }

    /// Drop references to garments that no longer exist.
    pub fn retain_known(&mut self, exists: impl Fn(GarmentId) -> bool) {
        for ids in self.entries.values_mut() {
            ids.retain(|id| exists(*id));
        }
        self.entries.retain(|_, ids| !ids.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Category, Garment, Wardrobe};

    #[test]
    fn daystamp_from_seconds() {
        assert_eq!(DayStamp::from_unix_seconds(0), DayStamp(0));
        assert_eq!(DayStamp::from_unix_seconds(86_400 * 3 + 5), DayStamp(3));
        assert_eq!(DayStamp::from_unix_seconds(-1), DayStamp(-1));
    }

    #[test]
    fn tracks_last_worn_and_counts() {
        let mut w = Wardrobe::new();
        let tee = w.add(Garment::new("tee", Category::TShirt, vec![]));
        let jeans = w.add(Garment::new("jeans", Category::Jeans, vec![]));

        let mut log = WearLog::new();
        log.record(DayStamp(100), [tee, jeans]);
        log.record(DayStamp(103), [tee]);

        assert_eq!(log.days_since_worn(tee, DayStamp(105)), Some(2));
        assert_eq!(log.days_since_worn(jeans, DayStamp(105)), Some(5));
        assert_eq!(log.wear_count(tee), 2);

        // Future entries are ignored relative to "today".
        assert_eq!(log.days_since_worn(tee, DayStamp(101)), Some(1));
    }

    #[test]
    fn retain_known_drops_dangling_ids() {
        let mut w = Wardrobe::new();
        let tee = w.add(Garment::new("tee", Category::TShirt, vec![]));
        let gone = w.add(Garment::new("gone", Category::Jeans, vec![]));
        w.remove(gone);

        let mut log = WearLog::new();
        log.record(DayStamp(1), [tee, gone]);
        log.retain_known(|id| w.get(id).is_some());
        assert_eq!(log.wear_count(gone), 0);
        assert_eq!(log.wear_count(tee), 1);
    }
}
