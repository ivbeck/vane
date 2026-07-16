//! Platform shims: persistent storage and "today", the only two things the
//! app needs from the outside world besides HTTP.
//!
//! * **Web (wasm32):** `localStorage` + `js_sys::Date`.
//! * **Native (desktop/Android):** a JSON file in the platform data dir +
//!   `SystemTime`.

use vane_core::DayStamp;

const STORAGE_KEY: &str = "vane-state-v1";

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::STORAGE_KEY;

    fn local_storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok().flatten()
    }

    pub fn load() -> Option<String> {
        local_storage()?.get_item(STORAGE_KEY).ok().flatten()
    }

    pub fn save(json: &str) {
        if let Some(storage) = local_storage() {
            let _ = storage.set_item(STORAGE_KEY, json);
        }
    }

    pub fn now_unix_seconds() -> i64 {
        (js_sys::Date::now() / 1000.0) as i64
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::STORAGE_KEY;
    use std::path::PathBuf;

    fn state_path() -> Option<PathBuf> {
        let dirs = directories::ProjectDirs::from("de", "ivbeck", "vane")?;
        Some(dirs.data_dir().join(format!("{STORAGE_KEY}.json")))
    }

    pub fn load() -> Option<String> {
        std::fs::read_to_string(state_path()?).ok()
    }

    pub fn save(json: &str) {
        if let Some(path) = state_path() {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, json);
        }
    }

    pub fn now_unix_seconds() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }
}

pub fn load() -> Option<String> {
    imp::load()
}

pub fn save(json: &str) {
    imp::save(json)
}

/// Today as a [`DayStamp`], from the platform clock.
pub fn today() -> DayStamp {
    DayStamp::from_unix_seconds(imp::now_unix_seconds())
}
