//! The "Closet" view: add garments (photo → analysis → suggestion) and
//! manage the wardrobe.

use super::{update_state, use_app_state, Swatch};
use crate::photos::{import_photo, PhotoImport};
use crate::platform;
use dioxus::prelude::*;
use vane_core::{Category, Formality, Garment, GarmentId, Rgb, Warmth};

#[component]
pub fn ClosetView() -> Element {
    let state = use_app_state();
    let garments: Vec<GarmentId> = state.read().wardrobe.iter().map(|(id, _)| id).collect();

    rsx! {
        section { class: "view",
            AddGarmentForm {}
            if garments.is_empty() {
                div { class: "empty-hint",
                    p { "Your closet is empty." }
                    p { "Snap your clothes one by one — Vane learns your wardrobe from photos." }
                }
            } else {
                div { class: "closet-grid",
                    for id in garments {
                        GarmentCard { id }
                    }
                }
            }
        }
    }
}

#[component]
fn AddGarmentForm() -> Element {
    let state = use_app_state();
    let mut name = use_signal(String::new);
    let mut category = use_signal(|| None::<Category>);
    let mut warmth = use_signal(|| None::<Warmth>);
    let mut formality = use_signal(|| None::<Formality>);
    let mut water = use_signal(|| false);
    let mut import = use_signal(|| None::<PhotoImport>);
    let mut manual_color = use_signal(|| None::<Rgb>);
    let mut error = use_signal(|| None::<String>);

    // What the form will actually save, category defaults filling the gaps.
    let effective_category = category().unwrap_or(Category::TShirt);
    let effective_warmth = warmth().unwrap_or(effective_category.default_warmth());
    let effective_formality = formality().unwrap_or(effective_category.default_formality());

    let on_file = move |evt: FormEvent| async move {
        error.set(None);
        let Some(file) = evt.files().into_iter().next() else {
            return;
        };
        match file.read_bytes().await {
            Ok(bytes) => {
                let result = import_photo(&bytes, &state.peek().wardrobe);
                match result {
                    Ok(p) => {
                        if category().is_none() {
                            if let Some(suggestion) = &p.suggested {
                                category.set(Some(suggestion.label));
                            }
                        }
                        import.set(Some(p));
                    }
                    Err(e) => error.set(Some(format!("Could not analyse photo: {e}"))),
                }
            }
            Err(e) => error.set(Some(format!("Could not read file: {e}"))),
        }
    };

    let mut save = move || {
        let cat = effective_category;
        let colors: Vec<Rgb> = match (&import(), manual_color()) {
            (Some(p), _) => p.analysis.dominant_colors(),
            (None, Some(c)) => vec![c],
            (None, None) => vec![],
        };
        let final_name = {
            let n = name().trim().to_string();
            if n.is_empty() {
                cat.label().to_string()
            } else {
                n
            }
        };
        let mut garment = Garment::new(final_name, cat, colors);
        garment.warmth = effective_warmth;
        garment.formality = effective_formality;
        garment.water_resistant = water() || cat.default_water_resistant();
        garment.features = import().map(|p| p.analysis.features);
        let thumbnail = import().map(|p| p.thumbnail);
        update_state(state, move |s| {
            let id = s.wardrobe.add(garment);
            if let Some(t) = thumbnail {
                s.photos.insert(id.raw(), t);
            }
        });
        name.set(String::new());
        category.set(None);
        warmth.set(None);
        formality.set(None);
        water.set(false);
        import.set(None);
        manual_color.set(None);
        error.set(None);
    };

    rsx! {
        div { class: "card add-form",
            div { class: "card-title", "Add a garment" }

            label { class: "file-drop",
                input {
                    r#type: "file",
                    accept: "image/png,image/jpeg,image/webp",
                    onchange: on_file,
                }
                if let Some(p) = import() {
                    img { class: "preview", src: "{p.thumbnail}", alt: "preview" }
                } else {
                    span { "📷 Photo of the garment (optional)" }
                }
            }

            if let Some(p) = import() {
                div { class: "row wrap",
                    span { class: "muted", "Detected colours:" }
                    for entry in p.analysis.palette.iter().take(3) {
                        Swatch { color: entry.color }
                    }
                    if let Some(suggestion) = &p.suggested {
                        span { class: "muted",
                            "· looks like a {suggestion.label.label()} "
                            "({(suggestion.confidence.value() * 100.0).round() as u32}%)"
                        }
                    }
                }
            } else {
                div { class: "row",
                    span { class: "muted", "No photo? Pick the main colour:" }
                    input {
                        r#type: "color",
                        value: manual_color().map(|c| c.css_hex()).unwrap_or_else(|| "#808080".into()),
                        oninput: move |e| manual_color.set(parse_hex(&e.value())),
                    }
                }
            }

            div { class: "row",
                input {
                    placeholder: "Name, e.g. “Green flannel”",
                    value: "{name}",
                    oninput: move |e| name.set(e.value()),
                }
            }

            div { class: "form-grid",
                label { "Category"
                    select {
                        onchange: move |e| {
                            let cat = e.value().parse::<usize>().ok()
                                .and_then(|i| Category::ALL.get(i).copied());
                            category.set(cat);
                            warmth.set(None);
                            formality.set(None);
                        },
                        for (i, c) in Category::ALL.iter().enumerate() {
                            option {
                                value: "{i}",
                                selected: effective_category == *c,
                                "{c.label()}"
                            }
                        }
                    }
                }
                label { "Warmth"
                    select {
                        onchange: move |e| {
                            warmth.set(e.value().parse::<usize>().ok()
                                .and_then(|i| Warmth::ALL.get(i).copied()));
                        },
                        for (i, w) in Warmth::ALL.iter().enumerate() {
                            option {
                                value: "{i}",
                                selected: effective_warmth == *w,
                                "{w.label()}"
                            }
                        }
                    }
                }
                label { "Formality"
                    select {
                        onchange: move |e| {
                            formality.set(e.value().parse::<usize>().ok()
                                .and_then(|i| Formality::ALL.get(i).copied()));
                        },
                        for (i, f) in Formality::ALL.iter().enumerate() {
                            option {
                                value: "{i}",
                                selected: effective_formality == *f,
                                "{f.label()}"
                            }
                        }
                    }
                }
                label { class: "check",
                    input {
                        r#type: "checkbox",
                        checked: water(),
                        onchange: move |e| water.set(e.checked()),
                    }
                    "Water resistant"
                }
            }

            if let Some(e) = error() {
                p { class: "error", "{e}" }
            }

            button { class: "btn primary", onclick: move |_| save(), "Add to closet" }
        }
    }
}

#[component]
fn GarmentCard(id: GarmentId) -> Element {
    let state = use_app_state();
    let s = state.read();
    let Some(garment) = s.wardrobe.get(id) else {
        return rsx! {};
    };
    let photo = s.photo_for(id).cloned();
    let name = garment.name.clone();
    let category = garment.category;
    let warmth = garment.warmth;
    let formality = garment.formality;
    let colors: Vec<Rgb> = garment.colors.iter().take(3).copied().collect();
    let wear_count = s.log.wear_count(id);
    let last_worn = s.log.days_since_worn(id, platform::today());
    drop(s);

    rsx! {
        div { class: "card garment",
            div { class: "garment-media",
                if let Some(src) = photo {
                    img { src: "{src}", alt: "{name}" }
                } else if let Some(color) = colors.first() {
                    div { class: "garment-swatch", style: "background:{color.css_hex()}" }
                } else {
                    div { class: "garment-swatch placeholder", "👕" }
                }
            }
            div { class: "garment-body",
                div { class: "garment-name", "{name}" }
                div { class: "muted", "{category.label()} · {warmth.label()} · {formality.label()}" }
                div { class: "row wrap",
                    for c in colors {
                        Swatch { color: c }
                    }
                    span { class: "muted",
                        match last_worn {
                            None => "never worn".to_string(),
                            Some(0) => format!("worn today · {wear_count}×"),
                            Some(d) => format!("worn {d}d ago · {wear_count}×"),
                        }
                    }
                }
            }
            button {
                class: "btn danger",
                title: "Remove",
                onclick: move |_| update_state(state, |s| s.remove_garment(id)),
                "✕"
            }
        }
    }
}

fn parse_hex(hex: &str) -> Option<Rgb> {
    let hex = hex.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Rgb::new(r, g, b))
}
