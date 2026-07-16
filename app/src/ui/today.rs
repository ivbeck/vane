//! The "Today" view: weather, mood, occasion → ranked outfits.

use super::{update_state, use_app_state, GarmentChip};
use crate::platform;
use crate::state::Place;
use crate::weather_api;
use dioxus::prelude::*;
use vane_core::feedback::Reaction;
use vane_core::{recommend, Conditions, Formality, Mood, Request, ScoredOutfit};

#[component]
pub fn TodayView() -> Element {
    let state = use_app_state();
    let mood = use_signal(|| None::<Mood>);
    let occasion = use_signal(|| None::<Formality>);
    let location = use_signal(|| state.peek().location.clone());

    let weather = use_resource(move || {
        let place = location();
        async move {
            match place {
                Some(p) => Some(weather_api::fetch_conditions(&p).await),
                None => None,
            }
        }
    });

    let conditions: Option<Conditions> = match &*weather.read_unchecked() {
        Some(Some(Ok(c))) => Some(*c),
        _ => None,
    };

    let request = Request {
        conditions,
        mood: mood(),
        occasion: occasion(),
        today: platform::today(),
    };
    let recommendations = {
        let s = state.read();
        recommend(&s.wardrobe, &request, &s.log, &s.prefs, 3)
    };

    rsx! {
        section { class: "view",
            WeatherCard { location, weather }
            MoodPicker { mood }
            OccasionPicker { occasion }
            match recommendations {
                Ok(outfits) => rsx! {
                    div { class: "outfits",
                        for (rank, outfit) in outfits.into_iter().enumerate() {
                            OutfitCard { rank, outfit }
                        }
                    }
                },
                Err(e) => rsx! {
                    div { class: "empty-hint",
                        p { "Can't build an outfit yet: {e}." }
                        p { "Add pieces in the Closet tab and come back." }
                    }
                },
            }
        }
    }
}

#[component]
fn WeatherCard(
    location: Signal<Option<Place>>,
    weather: Resource<Option<Result<Conditions, String>>>,
) -> Element {
    let state = use_app_state();
    let mut city_input = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);

    let mut set_city = move || {
        let query = city_input().trim().to_string();
        if query.is_empty() || busy() {
            return;
        }
        busy.set(true);
        error.set(None);
        spawn(async move {
            match weather_api::geocode(&query).await {
                Ok(place) => {
                    location.set(Some(place.clone()));
                    update_state(state, |s| s.location = Some(place));
                    city_input.set(String::new());
                }
                Err(e) => error.set(Some(e)),
            }
            busy.set(false);
        });
    };

    rsx! {
        div { class: "card weather",
            div { class: "card-title", "Weather" }
            match (&location(), &*weather.read_unchecked()) {
                (None, _) => rsx! { p { class: "muted", "Set a city to factor weather into outfits." } },
                (Some(p), Some(Some(Ok(c)))) => rsx! {
                    div { class: "weather-now",
                        span { class: "weather-emoji", "{c.sky.emoji()}" }
                        div {
                            div { class: "weather-temp", "{c.temperature}" }
                            div { class: "muted",
                                "{c.sky.label()} · feels like {c.feels_like()} · wind {c.wind_kmh:.0} km/h"
                            }
                            div { class: "muted", "{p.name}" }
                        }
                    }
                },
                (Some(p), Some(Some(Err(e)))) => rsx! {
                    p { class: "error", "Weather for {p.name} unavailable: {e}" }
                },
                (Some(_), _) => rsx! { p { class: "muted", "Loading weather…" } },
            }
            div { class: "row",
                input {
                    placeholder: "City, e.g. Berlin",
                    value: "{city_input}",
                    oninput: move |e| city_input.set(e.value()),
                    onkeydown: move |e| {
                        if e.key() == Key::Enter {
                            set_city();
                        }
                    },
                }
                button {
                    class: "btn",
                    disabled: busy(),
                    onclick: move |_| set_city(),
                    if busy() { "…" } else { "Set" }
                }
            }
            if let Some(e) = error() {
                p { class: "error", "{e}" }
            }
        }
    }
}

#[component]
fn MoodPicker(mood: Signal<Option<Mood>>) -> Element {
    rsx! {
        div { class: "card",
            div { class: "card-title", "Mood" }
            div { class: "chips",
                for m in Mood::ALL {
                    button {
                        class: if mood() == Some(m) { "pill active" } else { "pill" },
                        onclick: move |_| {
                            mood.set(if mood() == Some(m) { None } else { Some(m) })
                        },
                        "{m.emoji()} {m.label()}"
                    }
                }
            }
        }
    }
}

#[component]
fn OccasionPicker(occasion: Signal<Option<Formality>>) -> Element {
    rsx! {
        div { class: "card",
            div { class: "card-title", "Occasion" }
            div { class: "chips",
                for f in Formality::ALL {
                    button {
                        class: if occasion() == Some(f) { "pill active" } else { "pill" },
                        onclick: move |_| {
                            occasion.set(if occasion() == Some(f) { None } else { Some(f) })
                        },
                        "{f.label()}"
                    }
                }
            }
        }
    }
}

#[component]
fn OutfitCard(rank: usize, outfit: ScoredOutfit) -> Element {
    let state = use_app_state();
    let mut reacted = use_signal(|| false);
    let mut worn = use_signal(|| false);
    let ids = outfit.outfit.garment_ids();
    let percent = (outfit.score.value() * 100.0).round() as u32;
    let title = match rank {
        0 => "Today's pick".to_string(),
        _ => format!("Alternative {rank}"),
    };

    let ids_wear = ids.clone();
    let ids_like = ids.clone();
    let ids_dislike = ids.clone();

    rsx! {
        div { class: "card outfit",
            div { class: "outfit-head",
                span { class: "card-title", "{title}" }
                span { class: "score", "{percent}% match" }
            }
            div { class: "score-bar",
                div { class: "score-fill", style: "width:{percent}%" }
            }
            div { class: "outfit-items",
                for id in ids.iter().copied() {
                    GarmentChip { id }
                }
            }
            ul { class: "rationale",
                for reason in outfit.rationale.iter() {
                    li { "{reason}" }
                }
            }
            div { class: "row",
                button {
                    class: "btn primary",
                    disabled: worn(),
                    onclick: move |_| {
                        let ids = ids_wear.clone();
                        update_state(state, move |s| {
                            s.log.record(platform::today(), ids);
                        });
                        worn.set(true);
                    },
                    if worn() { "Logged ✓" } else { "Wear this" }
                }
                button {
                    class: "btn",
                    disabled: reacted(),
                    title: "More of this",
                    onclick: move |_| {
                        let ids = ids_like.clone();
                        update_state(state, move |s| s.prefs.learn(ids, Reaction::Like));
                        reacted.set(true);
                    },
                    "👍"
                }
                button {
                    class: "btn",
                    disabled: reacted(),
                    title: "Less of this",
                    onclick: move |_| {
                        let ids = ids_dislike.clone();
                        update_state(state, move |s| s.prefs.learn(ids, Reaction::Dislike));
                        reacted.set(true);
                    },
                    "👎"
                }
            }
        }
    }
}
