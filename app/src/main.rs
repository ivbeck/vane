//! Vane — what to wear today.
//!
//! One Dioxus codebase for web (WASM), Android and desktop. All intelligence
//! lives in `vane-core`; this crate is UI, storage and the weather API call.

mod photos;
mod platform;
mod state;
mod ui;
mod update;
mod weather_api;

fn main() {
    dioxus::launch(ui::App);
}
