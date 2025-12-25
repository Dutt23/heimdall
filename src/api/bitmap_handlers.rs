use crate::api::AppState;
use crate::cache::BitmapStore;
use axum::{extract::State, response::IntoResponse, Json};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct AddRelationshipRequest {
    pub tenant_id: String,
    pub subject_srn: String,
    pub resource_srn: String,
}

#[derive(Debug, Deserialize)]
pub struct AddBatchRequest {
    pub relationships: Vec<AddRelationshipRequest>,
}

#[derive(Debug, Serialize)]
pub struct BitmapResponse {
    pub success: bool,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct BatchResponse {
    pub success: bool,
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

/// POST /bitmap/add
#[axum::debug_handler]
pub async fn add_bitmap_relationship(
    State(state): State<AppState>,
    Json(req): Json<AddRelationshipRequest>,
) -> Result<impl IntoResponse, AppError> {
    state.bitmap_store.add(&req.tenant_id, &req.subject_srn, &req.resource_srn).await?;

    Ok(Json(BitmapResponse {
        success: true,
        message: format!("Added: {} → {}", req.subject_srn, req.resource_srn),
    }))
}

/// POST /bitmap/add-batch
#[axum::debug_handler]
pub async fn add_bitmap_batch(
    State(state): State<AppState>,
    Json(req): Json<AddBatchRequest>,
) -> Result<impl IntoResponse, AppError> {
    let relationships: Vec<(String, String, String)> = req
        .relationships
        .iter()
        .map(|r| (r.tenant_id.clone(), r.subject_srn.clone(), r.resource_srn.clone()))
        .collect();

    let results = state.bitmap_store.add_batch(&relationships).await?;

    let mut succeeded = 0;
    let mut failed = 0;
    let mut errors = Vec::new();

    for result in results {
        match result {
            Ok(_) => succeeded += 1,
            Err(e) => {
                failed += 1;
                errors.push(e);
            }
        }
    }

    Ok(Json(BatchResponse {
        success: failed == 0,
        total: relationships.len(),
        succeeded,
        failed,
        errors,
    }))
}

use super::AppError;
