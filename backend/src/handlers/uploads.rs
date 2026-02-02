//! Image upload and serve: POST /uploads (multipart), GET /uploads/:filename.

use axum::{
    extract::{Multipart, Path, State},
    http::{header, StatusCode},
    response::IntoResponse,
    Json,
};
use std::path::PathBuf;
use uuid::Uuid;

use crate::AppState;

/// POST /uploads — multipart form with field "file"; save to upload_dir, return { path }.
pub async fn upload(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let upload_dir = state.upload_dir.as_path();
    let mut data: Option<(Vec<u8>, String)> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?
    {
        if field.name().as_deref() != Some("file") {
            continue;
        }
        let name = field
            .file_name()
            .map(String::from)
            .unwrap_or_else(|| "image".to_string());
        let ext = PathBuf::from(&name)
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_lowercase())
            .filter(|e| matches!(e.as_str(), "jpg" | "jpeg" | "png" | "gif" | "webp"))
            .unwrap_or_else(|| "jpg".to_string());
        let bytes = field
            .bytes()
            .await
            .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
        data = Some((bytes.to_vec(), ext));
        break;
    }

    let (bytes, ext) = data.ok_or_else(|| (StatusCode::BAD_REQUEST, "missing field: file".to_string()))?;
    if bytes.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "file is empty".to_string()));
    }

    std::fs::create_dir_all(upload_dir).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let filename = format!("{}.{}", Uuid::new_v4(), ext);
    let path = upload_dir.join(&filename);
    std::fs::write(&path, &bytes).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let relative = format!("uploads/{}", filename);
    Ok(Json(serde_json::json!({ "path": relative })))
}

/// GET /uploads/:filename — serve file from upload_dir (safe filename only).
pub async fn serve(
    State(state): State<AppState>,
    Path(filename): Path<String>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    if filename.is_empty() || filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        return Err((StatusCode::BAD_REQUEST, "invalid filename".to_string()));
    }
    let path = state.upload_dir.join(&filename);
    if !path.starts_with(&state.upload_dir) {
        return Err((StatusCode::BAD_REQUEST, "invalid path".to_string()));
    }
    let bytes = std::fs::read(&path).map_err(|_| (StatusCode::NOT_FOUND, "file not found".to_string()))?;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("bin");
    let content_type = match ext {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    };
    Ok((
        [(header::CONTENT_TYPE, content_type)],
        bytes,
    ))
}
