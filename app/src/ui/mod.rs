//! UI root: state context, tab navigation, shared widgets.

mod closet;
mod today;

use crate::state::AppState;
use dioxus::prelude::*;
use vane_core::{Garment, GarmentId, Rgb};

const STYLE: &str = include_str!("../../assets/style.css");

/// Shared handle to the persisted application state.
pub fn use_app_state() -> Signal<AppState> {
    use_context::<Signal<AppState>>()
}

/// Mutate state and persist the result in one step.
pub fn update_state(mut state: Signal<AppState>, f: impl FnOnce(&mut AppState)) {
    {
        let mut s = state.write();
        f(&mut s);
    }
    state.read().persist();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Today,
    Closet,
}

#[component]
pub fn App() -> Element {
    use_context_provider(|| Signal::new(AppState::load()));
    let mut tab = use_signal(|| Tab::Today);
    let state = use_app_state();
    let closet_count = state.read().wardrobe.len();

    rsx! {
        style { dangerous_inner_html: STYLE }
        div { class: "shell",
            header { class: "topbar",
                h1 { "Vane" }
                span { class: "tagline", "what to wear today" }
            }
            UpdateBanner {}
            main { class: "content",
                match tab() {
                    Tab::Today => rsx! { today::TodayView {} },
                    Tab::Closet => rsx! { closet::ClosetView {} },
                }
            }
            nav { class: "tabbar",
                button {
                    class: if tab() == Tab::Today { "tab active" } else { "tab" },
                    onclick: move |_| tab.set(Tab::Today),
                    "☀️ Today"
                }
                button {
                    class: if tab() == Tab::Closet { "tab active" } else { "tab" },
                    onclick: move |_| tab.set(Tab::Closet),
                    "👕 Closet ({closet_count})"
                }
            }
        }
    }
}

/// Update banner for installed builds (no-op on web, which is always
/// current). Links to the GitHub release; nothing downloads silently.
#[component]
fn UpdateBanner() -> Element {
    let update = use_resource(crate::update::check_for_update);
    match &*update.read_unchecked() {
        Some(Some(available)) => {
            let version = available.version;
            let url = available.url.clone();
            rsx! {
                a { class: "update-banner", href: "{url}", target: "_blank",
                    "⬆️ Vane {version} is available — tap to download"
                }
            }
        }
        _ => rsx! {},
    }
}

/// A small colour swatch.
#[component]
pub fn Swatch(color: Rgb) -> Element {
    rsx! {
        span {
            class: "swatch",
            style: "background:{color.css_hex()}",
            title: "{color.css_hex()}",
        }
    }
}

/// Compact garment representation: photo (or swatch) + name.
#[component]
pub fn GarmentChip(id: GarmentId) -> Element {
    let state = use_app_state();
    let s = state.read();
    let Some(garment): Option<&Garment> = s.wardrobe.get(id) else {
        return rsx! { span { class: "chip missing", "(removed)" } };
    };
    let photo = s.photo_for(id).cloned();
    rsx! {
        span { class: "chip",
            if let Some(src) = photo {
                img { class: "chip-photo", src: "{src}", alt: "{garment.name}" }
            } else if let Some(color) = garment.primary_color() {
                Swatch { color }
            }
            span { class: "chip-name", "{garment.name}" }
            span { class: "chip-cat", "{garment.category.label()}" }
        }
    }
}
