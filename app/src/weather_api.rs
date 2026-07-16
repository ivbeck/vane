//! Open-Meteo client (free, no API key): current conditions + geocoding.
//! The HTTP layer stays here in the app; `vane-core` only sees typed
//! [`Conditions`].

use crate::state::Place;
use serde::Deserialize;
use vane_core::{Celsius, Conditions, Sky};

#[derive(Debug, Deserialize)]
struct ForecastResponse {
    current: CurrentWeather,
}

#[derive(Debug, Deserialize)]
struct CurrentWeather {
    temperature_2m: f32,
    wind_speed_10m: f32,
    weather_code: u16,
}

/// Fetch current conditions for a place.
pub async fn fetch_conditions(place: &Place) -> Result<Conditions, String> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.4}&longitude={:.4}\
         &current=temperature_2m,wind_speed_10m,weather_code",
        place.latitude, place.longitude
    );
    let resp: ForecastResponse = reqwest::get(&url)
        .await
        .map_err(|e| format!("weather request failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("weather service error: {e}"))?
        .json()
        .await
        .map_err(|e| format!("unexpected weather response: {e}"))?;
    Ok(Conditions {
        temperature: Celsius(resp.current.temperature_2m),
        wind_kmh: resp.current.wind_speed_10m,
        sky: Sky::from_open_meteo_code(resp.current.weather_code),
    })
}

#[derive(Debug, Deserialize)]
struct GeocodeResponse {
    #[serde(default)]
    results: Vec<GeocodeResult>,
}

#[derive(Debug, Deserialize)]
struct GeocodeResult {
    name: String,
    latitude: f64,
    longitude: f64,
    #[serde(default)]
    country: Option<String>,
}

/// Resolve a city name to coordinates (best match).
pub async fn geocode(query: &str) -> Result<Place, String> {
    let url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=1",
        urlencode(query)
    );
    let resp: GeocodeResponse = reqwest::get(&url)
        .await
        .map_err(|e| format!("geocoding request failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("geocoding service error: {e}"))?
        .json()
        .await
        .map_err(|e| format!("unexpected geocoding response: {e}"))?;
    let hit = resp
        .results
        .into_iter()
        .next()
        .ok_or_else(|| format!("no place found for “{query}”"))?;
    let name = match &hit.country {
        Some(country) => format!("{}, {}", hit.name, country),
        None => hit.name.clone(),
    };
    Ok(Place {
        name,
        latitude: hit.latitude,
        longitude: hit.longitude,
    })
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .flat_map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                vec![b as char]
            }
            _ => format!("%{b:02X}").chars().collect(),
        })
        .collect()
}
