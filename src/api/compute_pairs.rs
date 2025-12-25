use crate::api::handlers::{AppState, AppError};
use crate::cache::PairToCheck;
use axum::{extract::State, response::IntoResponse, Json};
use serde::{Deserialize, Serialize};
use tracing::info;

#[derive(Debug, Deserialize)]
pub struct ComputePairsRequest {
    pub tenant_id: String,
    pub subject_srn: String,
    pub resource_srn: String,
}

#[derive(Debug, Serialize)]
pub struct ComputePairsResponse {
    pub pairs: Vec<PairToCheck>,
    pub total_pairs: usize,
}

/// POST /compute-pairs
/// Generic for any (subject, resource) query
pub async fn compute_pairs(
    State(state): State<AppState>,
    Json(req): Json<ComputePairsRequest>,
) -> Result<impl IntoResponse, AppError> {
    info!("Compute pairs: {} on {}", req.subject_srn, req.resource_srn);

    let pairs = state
        .compute_engine
        .compute_pairs(&req.tenant_id, &req.subject_srn, &req.resource_srn)
        .await?;

    Ok(Json(ComputePairsResponse {
        total_pairs: pairs.len(),
        pairs,
    }))
}
