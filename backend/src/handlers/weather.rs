//! Weather handler: GET /weather (Open-Meteo).

use axum::{extract::Query, Json};
use serde::Deserialize;

use crate::models::Weather;
use crate::services::weather;

#[derive(Debug, Deserialize)]
pub struct WeatherQuery {
    pub lat: Option<f64>,
    pub lon: Option<f64>,
}

/// GET /weather — current conditions. Use ?lat=&lon= or env WEATHER_LAT, WEATHER_LON.
pub async fn get_weather(
    Query(q): Query<WeatherQuery>,
) -> Result<Json<Weather>, (axum::http::StatusCode, String)> {
    let lat = q
        .lat
        .or_else(|| std::env::var("WEATHER_LAT").ok().and_then(|s| s.parse().ok()))
        .unwrap_or(52.52);
    let lon = q
        .lon
        .or_else(|| std::env::var("WEATHER_LON").ok().and_then(|s| s.parse().ok()))
        .unwrap_or(13.41);

    let weather = weather::fetch_weather(lat, lon)
        .await
        .map_err(|e| (axum::http::StatusCode::BAD_GATEWAY, format!("weather: {}", e)))?;
    Ok(Json(weather))
}
