use crate::api::handlers::{AppState, AppError};
use crate::cache::PairToCheck;
use axum::{extract::State, response::IntoResponse, Json, http::{StatusCode, header}};
use serde::{Deserialize, Serialize};
use tracing::info;

#[derive(Debug, Deserialize)]
pub struct ComputePairsRequest {
    pub tenant_id: String,
    pub subject_srn: String,
    pub resource_srn: String,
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
    info!("Compute pairs ({}): {} on {}", format_str, req.subject_srn, req.resource_srn);

    let pairs = state
        .compute_engine
        .compute_pairs(&req.tenant_id, &req.subject_srn, &req.resource_srn)
        .await?;

    let response = ComputePairsResponse {
        total_pairs: pairs.len(),
        pairs,
    };

    // Return in requested format
    // Offload serialization to spawn_blocking to avoid blocking Tokio workers
    match format {
        ResponseFormat::Json => {
            let bytes = tokio::task::spawn_blocking(move || {
                serde_json::to_vec(&response)
            })
            .await
            .map_err(|e| anyhow::anyhow!("Spawn blocking failed: {}", e))?
            .map_err(|e| anyhow::anyhow!("JSON serialization failed: {}", e))?;

            Ok((
                StatusCode::OK,
                [(header::CONTENT_TYPE, "application/json")],
                bytes,
            ).into_response())
        }
        ResponseFormat::Msgpack => {
            let bytes = tokio::task::spawn_blocking(move || {
                rmp_serde::to_vec(&response)
            })
            .await
            .map_err(|e| anyhow::anyhow!("Spawn blocking failed: {}", e))?
            .map_err(|e| anyhow::anyhow!("MessagePack serialization failed: {}", e))?;

            Ok((
                StatusCode::OK,
                [(header::CONTENT_TYPE, "application/msgpack")],
                bytes,
            ).into_response())
        }
    }
}
