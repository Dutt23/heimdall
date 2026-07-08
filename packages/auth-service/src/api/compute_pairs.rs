use crate::api::handlers::{AppState, AppError};
use crate::cache::PairToCheck;
use axum::{extract::State, response::IntoResponse, Json, http::{StatusCode, header, HeaderMap, HeaderValue}};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::info;

#[derive(Debug, Deserialize)]
pub struct ComputePairsRequest {
    pub tenant_id: String,
    pub subject_type: String,
    pub subject_id: u32,
    pub resource_type: String,
    pub resource_id: u32,
    pub format: Option<ResponseFormat>,
}

#[derive(Debug, Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum ResponseFormat {
    Json,
    Msgpack,
}

impl Default for ResponseFormat {
    fn default() -> Self {
        Self::Json
    }
}

#[derive(Debug, Serialize)]
pub struct ComputePairsResponse {
    pub pairs: Vec<PairToCheck>,
    pub total_pairs: usize,
}

/// POST /compute-pairs
/// Generic for any (subject, resource) query
/// Supports both JSON and MessagePack response formats via "format" parameter
/// If format is not specified, uses DEFAULT_RESPONSE_FORMAT env variable (defaults to json)
pub async fn compute_pairs(
    State(state): State<AppState>,
    Json(req): Json<ComputePairsRequest>,
) -> Result<impl IntoResponse, AppError> {
    let request_start = std::time::Instant::now();

    // Use format from request, or default from config
    let format = req.format.unwrap_or_else(|| {
        match state.default_response_format.to_lowercase().as_str() {
            "msgpack" | "messagepack" => ResponseFormat::Msgpack,
            _ => ResponseFormat::Json,
        }
    });

    let format_str = match format {
        ResponseFormat::Json => "JSON",
        ResponseFormat::Msgpack => "MessagePack",
    };

    // Build cache key: tenant:subject_type:subject_id:resource_type:resource_id:format
    let cache_key = format!("{}:{}:{}:{}:{}:{}",
        req.tenant_id, req.subject_type, req.subject_id, req.resource_type, req.resource_id, format_str);

    // Check if cached (for logging)
    let was_cached = state.response_cache.get(&cache_key).await.is_some();

    // Use try_get_with for automatic request coalescing
    let bytes_arc = state.response_cache
        .try_get_with(cache_key, async {
            info!("Response cache MISS ({}): {}:{} on {}:{}",
                format_str, req.subject_type, req.subject_id, req.resource_type, req.resource_id);

            // Convert string types to enums (simple validation)
            let subject_type = crate::cache::type_conversion::parse_principal_type(&req.subject_type)
                .ok_or_else(|| anyhow::anyhow!("Unknown principal type: {}", req.subject_type))?;
            let resource_type = crate::cache::type_conversion::parse_resource_type(&req.resource_type)
                .ok_or_else(|| anyhow::anyhow!("Unknown resource type: {}", req.resource_type))?;

            // Compute pairs - clean API with just types and IDs!
            let pairs = state
                .compute_engine
                .compute_pairs(&req.tenant_id, subject_type, req.subject_id, resource_type, req.resource_id)
                .await
                .map_err(|e| anyhow::anyhow!("Compute failed: {}", e))?;

            let response = ComputePairsResponse {
                total_pairs: pairs.len(),
                pairs,
            };

            // Serialize in spawn_blocking
            let bytes = match format {
                ResponseFormat::Json => {
                    tokio::task::spawn_blocking(move || serde_json::to_vec(&response))
                        .await
                        .map_err(|e| anyhow::anyhow!("Spawn blocking failed: {}", e))?
                        .map_err(|e| anyhow::anyhow!("JSON serialization failed: {}", e))?
                }
                ResponseFormat::Msgpack => {
                    tokio::task::spawn_blocking(move || rmp_serde::to_vec(&response))
                        .await
                        .map_err(|e| anyhow::anyhow!("Spawn blocking failed: {}", e))?
                        .map_err(|e| anyhow::anyhow!("MessagePack serialization failed: {}", e))?
                }
            };

            Ok::<Arc<Vec<u8>>, anyhow::Error>(Arc::new(bytes))
        })
        .await
        .map_err(|e| anyhow::anyhow!("Cache error: {}", e))?;

    if was_cached {
        info!("Response cache HIT ({})", format_str);
    }

    let total_time = request_start.elapsed().as_millis();

    let content_type = match format {
        ResponseFormat::Json => "application/json",
        ResponseFormat::Msgpack => "application/msgpack",
    };

    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert("X-Processing-Time-Ms", HeaderValue::from_str(&total_time.to_string()).unwrap());
    headers.insert("X-Cache-Hit", HeaderValue::from_static(if was_cached { "true" } else { "false" }));
    headers.insert("X-Payload-Size-Bytes", HeaderValue::from_str(&bytes_arc.len().to_string()).unwrap());

    Ok((StatusCode::OK, headers, (*bytes_arc).clone()).into_response())
}
