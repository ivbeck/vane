//! Weather service: fetch current conditions from Open-Meteo (free, no API key).
//! https://open-meteo.com/

use crate::models::Weather;
use serde::Deserialize;

const OPEN_METEO_URL: &str = "https://api.open-meteo.com/v1/forecast";

#[derive(Debug, Deserialize)]
struct OpenMeteoResponse {
    current: OpenMeteoCurrent,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoCurrent {
    temperature_2m: f64,
    precipitation: f64,
    wind_speed_10m: f64,
    #[serde(default)]
    relative_humidity_2m: Option<u8>,
}

/// Fetch current weather for the given coordinates (WGS84).
/// Wind from Open-Meteo is km/h; we convert to m/s.
pub async fn fetch_weather(lat: f64, lon: f64) -> Result<Weather, String> {
    let url = format!(
        "{}?latitude={}&longitude={}&current=temperature_2m,precipitation,wind_speed_10m,relative_humidity_2m",
        OPEN_METEO_URL, lat, lon
    );
    let client = reqwest::Client::new();
    let res = client
        .get(&url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json::<OpenMeteoResponse>()
        .await
        .map_err(|e| e.to_string())?;

    let c = res.current;
    let wind_mps = c.wind_speed_10m / 3.6; // km/h -> m/s
    Ok(Weather {
        temp_c: Some(c.temperature_2m),
        rain: c.precipitation > 0.0,
        wind_mps: Some(wind_mps),
        humidity_pct: c.relative_humidity_2m,
    })
}
