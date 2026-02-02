//! Clothing CRUD handlers.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde_json::json;

use crate::models::{Clothing, CreateClothing, UpdateClothing};
use crate::AppState;

/// List all clothing items.
pub async fn list(State(state): State<AppState>) -> Result<Json<Vec<Clothing>>, (StatusCode, String)> {
    let rows = sqlx::query_as!(
        ClothingRow,
        r#"SELECT id, name, category, color, material, image_path, created_at, updated_at FROM clothing ORDER BY created_at DESC"#
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let items = rows
        .into_iter()
        .map(|r| Clothing {
            id: r.id,
            name: r.name,
            category: r.category,
            color: r.color,
            material: r.material,
            image_path: r.image_path,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
        .collect();
    Ok(Json(items))
}

/// Get one clothing item by id.
pub async fn get(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Clothing>, (StatusCode, String)> {
    let row = sqlx::query_as!(
        ClothingRow,
        r#"SELECT id, name, category, color, material, image_path, created_at, updated_at FROM clothing WHERE id = ?"#,
        id
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .ok_or_else(|| (StatusCode::NOT_FOUND, "clothing not found".to_string()))?;

    Ok(Json(Clothing {
        id: row.id,
        name: row.name,
        category: row.category,
        color: row.color,
        material: row.material,
        image_path: row.image_path,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }))
}

/// Create a clothing item.
pub async fn create(
    State(state): State<AppState>,
    Json(body): Json<CreateClothing>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, String)> {
    validate_category(&body.category)?;
    let now = now_utc();
    let row = sqlx::query(
        r#"INSERT INTO clothing (name, category, color, material, image_path, created_at, updated_at)
           VALUES (?, ?, ?, ?, ?, ?, ?)"#,
    )
    .bind(&body.name)
    .bind(&body.category)
    .bind(&body.color)
    .bind(&body.material)
    .bind(&body.image_path)
    .bind(&now)
    .bind(&now)
    .execute(&state.db)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let id = row.last_insert_rowid();
    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": id })),
    ))
}

/// Update a clothing item (partial).
pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<UpdateClothing>,
) -> Result<StatusCode, (StatusCode, String)> {
    let existing = sqlx::query_as!(
        ClothingRow,
        r#"SELECT id, name, category, color, material, image_path, created_at, updated_at FROM clothing WHERE id = ?"#,
        id
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .ok_or_else(|| (StatusCode::NOT_FOUND, "clothing not found".to_string()))?;

    if let Some(ref c) = body.category {
        validate_category(c)?;
    }

    let name = body.name.as_deref().unwrap_or(&existing.name);
    let category = body.category.as_deref().unwrap_or(&existing.category);
    let color = body.color.as_deref().unwrap_or(&existing.color);
    let material = body.material.as_ref().map(String::as_str).or(existing.material.as_deref());
    let image_path = body.image_path.as_deref().unwrap_or(&existing.image_path);
    let updated_at = now_utc();

    sqlx::query!(
        r#"UPDATE clothing SET name = ?, category = ?, color = ?, material = ?, image_path = ?, updated_at = ? WHERE id = ?"#,
        name,
        category,
        color,
        material,
        image_path,
        updated_at,
        id
    )
    .execute(&state.db)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(StatusCode::NO_CONTENT)
}

/// Delete a clothing item.
pub async fn delete(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, (StatusCode, String)> {
    let res = sqlx::query!(r#"DELETE FROM clothing WHERE id = ?"#, id)
        .execute(&state.db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    if res.rows_affected() == 0 {
        return Err((StatusCode::NOT_FOUND, "clothing not found".to_string()));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug)]
struct ClothingRow {
    id: i64,
    name: String,
    category: String,
    color: String,
    material: Option<String>,
    image_path: String,
    created_at: String,
    updated_at: String,
}

fn validate_category(c: &str) -> Result<(), (StatusCode, String)> {
    let _: crate::models::Category = c
        .parse()
        .map_err(|e: String| (StatusCode::BAD_REQUEST, e))?;
    Ok(())
}

fn now_utc() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    format!("{}", t)
}
