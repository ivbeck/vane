//! Stylist handler: suggest outfit of the day via Ollama.

use axum::{extract::State, Json};
use serde_json::Value;
use sqlx::Row;

use crate::models::{Outfit, OutfitItem, SuggestOutfitRequest};
use crate::AppState;

const DEFAULT_MODEL: &str = "llama3.2";

/// POST /suggest_outfit — get outfit suggestion from Ollama given occasion and optional weather.
pub async fn suggest_outfit(
    State(state): State<AppState>,
    Json(body): Json<SuggestOutfitRequest>,
) -> Result<Json<Outfit>, (axum::http::StatusCode, String)> {
    let rows = sqlx::query(
        r#"SELECT id, name, category, color FROM clothing ORDER BY category, name"#,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| (axum::http::StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let clothes: Vec<[Value; 4]> = rows
        .iter()
        .map(|row| {
            let id: i64 = row.get::<i64, _>(0);
            let name: String = row.get::<String, _>(1);
            let category: String = row.get::<String, _>(2);
            let color: String = row.get::<String, _>(3);
            [
                Value::Number(serde_json::Number::from(id)),
                Value::String(name),
                Value::String(category),
                Value::String(color),
            ]
        })
        .collect();

    let clothes_json = serde_json::to_string(&clothes).unwrap_or_else(|_| "[]".to_string());

    let temp = body.temp_c.unwrap_or(20.0);
    let rain = body.rain.unwrap_or(false);
    let wind = body.wind_mps.unwrap_or(0.0);

    let prompt = format!(
        r#"You are a wardrobe stylist. Given the occasion and weather, pick items from the wardrobe list to form one outfit.

Occasion: {}
Weather: temp {}°C, rain: {}, wind: {} m/s

Wardrobe (each item is [id, name, category, color]):
{}

Respond with ONLY a valid JSON object (no markdown, no explanation) with this shape:
{{ "items": [ {{ "id": <number>, "name": "<string>", "category": "<string>", "color": "<string>", "reasoning": "<short reason>" }} ], "note": "<optional one-line note>" }}
Pick at least one top, one bottom, and shoes if available. Use the exact id, name, category, color from the list."#,
        body.occasion,
        temp,
        rain,
        wind,
        clothes_json
    );

    let model = std::env::var("OLLAMA_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.to_string());
    let raw = state
        .ollama_client
        .generate(&model, &prompt)
        .await
        .map_err(|e| (axum::http::StatusCode::BAD_GATEWAY, format!("Ollama error: {}", e)))?;

    let outfit = parse_outfit_response(&raw).map_err(|e| {
        (
            axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            format!("Could not parse LLM response as outfit JSON: {}", e),
        )
    })?;

    Ok(Json(outfit))
}

fn parse_outfit_response(raw: &str) -> Result<Outfit, String> {
    let s = raw
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    let v: Value = serde_json::from_str(s).map_err(|e| e.to_string())?;
    let items: Vec<OutfitItem> = v
        .get("items")
        .and_then(|a| a.as_array())
        .ok_or("missing or invalid 'items' array")?
        .iter()
        .filter_map(|x| {
            let id = x.get("id")?.as_i64()?;
            let name = x.get("name")?.as_str()?.to_string();
            let category = x.get("category")?.as_str()?.to_string();
            let color = x.get("color")?.as_str()?.to_string();
            let reasoning = x.get("reasoning").and_then(|r| r.as_str()).map(String::from);
            Some(OutfitItem {
                id,
                name,
                category,
                color,
                reasoning,
            })
        })
        .collect();
    let note = v.get("note").and_then(|n| n.as_str()).map(String::from);
    Ok(Outfit { items, note })
}
