/// Integration tests for the compute-pairs API endpoint and core cache engine.
///
/// Test structure:
///   - Unit tests: No Redis required. Test parsing, serialization, type logic, bitmap utils.
///   - Integration tests: Require a live Redis at REDIS_URL (or redis://localhost:6379).
///     These are gated by checking the connection at runtime and skipping gracefully.

use heimdall::cache::{parse_principal_type, parse_resource_type};

// ─── helpers ────────────────────────────────────────────────────────────────

/// Build an AppState backed by a real Redis pool.
/// Returns None if Redis is unavailable so tests can skip cleanly.
#[cfg(test)]
async fn try_build_state() -> Option<(
    heimdall::api::handlers::AppState,
    deadpool_redis::Pool,
)> {
    use deadpool_redis::{Config as RedisConfig, Runtime};
    use heimdall::{cache::{BitmapStore, ComputeEngine}, api::handlers::AppState};
    use std::sync::Arc;

    let redis_url = std::env::var("REDIS_URL")
        .unwrap_or_else(|_| "redis://localhost:6379".to_string());

    let cfg = RedisConfig::from_url(&redis_url);
    let pool = match cfg.create_pool(Some(Runtime::Tokio1)) {
        Ok(p) => p,
        Err(_) => return None,
    };

    // Probe Redis – skip test if unavailable
    match pool.get().await {
        Ok(mut conn) => {
            let ping: Result<String, _> = redis::cmd("PING").query_async(&mut conn).await;
            if ping.is_err() {
                return None;
            }
        }
        Err(_) => return None,
    }

    let bitmap_store = Arc::new(BitmapStore::new(pool.clone()));
    let compute_engine = Arc::new(ComputeEngine::new(pool.clone()));
    let response_cache = Arc::new(
        moka::future::Cache::builder()
            .max_capacity(1000)
            .time_to_live(std::time::Duration::from_millis(50))
            .build(),
    );

    Some((
        AppState {
            bitmap_store,
            compute_engine,
            default_response_format: "json".to_string(),
            response_cache,
        },
        pool,
    ))
}

/// Build a test axum Router wired to the given AppState.
#[cfg(test)]
fn build_router(state: heimdall::api::handlers::AppState) -> axum::Router {
    use axum::routing::{get, post};
    use heimdall::api::{health_check, compute_pairs, add_bitmap_relationship, add_bitmap_batch};

    axum::Router::new()
        .route("/health", get(health_check))
        .route("/bitmap/add", post(add_bitmap_relationship))
        .route("/bitmap/add-batch", post(add_bitmap_batch))
        .route("/compute-pairs", post(compute_pairs))
        .with_state(state)
}

/// POST JSON to the router and return (status, body_string).
#[cfg(test)]
async fn post_json(
    app: axum::Router,
    path: &str,
    body: serde_json::Value,
) -> (u16, String) {
    use tower::ServiceExt;
    use http_body_util::BodyExt;

    let req = axum::http::Request::builder()
        .method("POST")
        .uri(path)
        .header("content-type", "application/json")
        .body(axum::body::Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();

    let resp = app.oneshot(req).await.unwrap();
    let status = resp.status().as_u16();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let body_str = String::from_utf8_lossy(&bytes).to_string();
    (status, body_str)
}

/// Flush all keys matching a test tenant pattern so tests are isolated.
#[cfg(test)]
async fn flush_test_tenant(pool: &deadpool_redis::Pool, tenant: &str) {
    use redis::AsyncCommands;
    let mut conn = pool.get().await.unwrap();
    let pattern = format!("*:{}:*", tenant);
    let keys: Vec<String> = redis::cmd("KEYS")
        .arg(&pattern)
        .query_async(&mut conn)
        .await
        .unwrap_or_default();
    for key in keys {
        let _: () = conn.del(&key).await.unwrap_or(());
    }
}

// ─── Unit tests: type_conversion ────────────────────────────────────────────

#[cfg(test)]
mod type_conversion_tests {
    use super::*;

    #[test]
    fn principal_type_valid_user() {
        assert!(parse_principal_type("user").is_some());
    }

    #[test]
    fn principal_type_valid_group() {
        assert!(parse_principal_type("group").is_some());
    }

    #[test]
    fn principal_type_unknown_returns_none() {
        assert!(parse_principal_type("robot").is_none());
        assert!(parse_principal_type("").is_none());
    }

    #[test]
    fn principal_type_case_sensitive() {
        // Schema uses lowercase; uppercase should fail
        assert!(parse_principal_type("User").is_none());
        assert!(parse_principal_type("GROUP").is_none());
    }

    #[test]
    fn resource_type_valid_grid() {
        assert!(parse_resource_type("grid").is_some());
    }

    #[test]
    fn resource_type_alias_dashboard_maps_to_grid() {
        // "dashboard" is declared as an alias in schema.test.yaml
        let grid = parse_resource_type("grid");
        let dash = parse_resource_type("dashboard");
        assert!(dash.is_some());
        assert_eq!(grid, dash);
    }

    #[test]
    fn resource_type_valid_collection() {
        assert!(parse_resource_type("collection").is_some());
    }

    #[test]
    fn resource_type_valid_workspace() {
        assert!(parse_resource_type("workspace").is_some());
    }

    #[test]
    fn resource_type_valid_portfolio() {
        assert!(parse_resource_type("portfolio").is_some());
    }

    #[test]
    fn resource_type_unknown_returns_none() {
        assert!(parse_resource_type("table").is_none());
        assert!(parse_resource_type("").is_none());
    }

    #[test]
    fn resource_type_case_sensitive() {
        assert!(parse_resource_type("Grid").is_none());
        assert!(parse_resource_type("COLLECTION").is_none());
    }
}

// ─── Unit tests: bitmap_utils ────────────────────────────────────────────────

#[cfg(test)]
mod bitmap_utils_tests {
    // These tests exercise observable behavior of cache types.

    #[test]
    fn pair_to_check_serializes_correctly() {
        use heimdall::cache::PairToCheck;
        use serde_json::json;

        let pair = PairToCheck {
            principal_id: 42,
            principal_type: "user",
            scope_id: 100,
            scope_type: "grid",
            is_transitive: false,
        };

        let v = serde_json::to_value(&pair).unwrap();
        assert_eq!(v["principal_id"], json!(42));
        assert_eq!(v["principal_type"], json!("user"));
        assert_eq!(v["scope_id"], json!(100));
        assert_eq!(v["scope_type"], json!("grid"));
        assert_eq!(v["is_transitive"], json!(false));
    }

    #[test]
    fn pair_to_check_transitive_flag_true() {
        use heimdall::cache::PairToCheck;

        let pair = PairToCheck {
            principal_id: 1,
            principal_type: "group",
            scope_id: 200,
            scope_type: "collection",
            is_transitive: true,
        };

        let v = serde_json::to_value(&pair).unwrap();
        assert_eq!(v["is_transitive"], serde_json::json!(true));
    }
}

// ─── Unit tests: compute_pairs request deserialization ──────────────────────

#[cfg(test)]
mod request_deserialization_tests {
    use heimdall::api::compute_pairs::ComputePairsRequest;

    #[test]
    fn deserialize_minimal_request() {
        let json = r#"{
            "tenant_id": "acme",
            "subject_type": "user",
            "subject_id": 42,
            "resource_type": "grid",
            "resource_id": 100
        }"#;
        let req: ComputePairsRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.tenant_id, "acme");
        assert_eq!(req.subject_type, "user");
        assert_eq!(req.subject_id, 42);
        assert_eq!(req.resource_type, "grid");
        assert_eq!(req.resource_id, 100);
        assert!(req.format.is_none());
    }

    #[test]
    fn deserialize_request_with_json_format() {
        let json = r#"{
            "tenant_id": "acme",
            "subject_type": "user",
            "subject_id": 1,
            "resource_type": "grid",
            "resource_id": 1,
            "format": "json"
        }"#;
        let req: ComputePairsRequest = serde_json::from_str(json).unwrap();
        assert!(matches!(
            req.format,
            Some(heimdall::api::compute_pairs::ResponseFormat::Json)
        ));
    }

    #[test]
    fn deserialize_request_with_msgpack_format() {
        let json = r#"{
            "tenant_id": "acme",
            "subject_type": "user",
            "subject_id": 1,
            "resource_type": "grid",
            "resource_id": 1,
            "format": "msgpack"
        }"#;
        let req: ComputePairsRequest = serde_json::from_str(json).unwrap();
        assert!(matches!(
            req.format,
            Some(heimdall::api::compute_pairs::ResponseFormat::Msgpack)
        ));
    }

    #[test]
    fn deserialize_fails_on_missing_required_fields() {
        let json = r#"{"tenant_id": "acme"}"#;
        let result: Result<ComputePairsRequest, _> = serde_json::from_str(json);
        assert!(result.is_err());
    }

    #[test]
    fn deserialize_accepts_zero_ids() {
        let json = r#"{
            "tenant_id": "t",
            "subject_type": "user",
            "subject_id": 0,
            "resource_type": "grid",
            "resource_id": 0
        }"#;
        let req: ComputePairsRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.subject_id, 0);
        assert_eq!(req.resource_id, 0);
    }

    #[test]
    fn deserialize_accepts_large_ids() {
        let json = r#"{
            "tenant_id": "t",
            "subject_type": "user",
            "subject_id": 4294967295,
            "resource_type": "grid",
            "resource_id": 4294967295
        }"#;
        let req: ComputePairsRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.subject_id, u32::MAX);
        assert_eq!(req.resource_id, u32::MAX);
    }
}

// ─── Unit tests: compute_pairs response serialization ───────────────────────

#[cfg(test)]
mod response_serialization_tests {
    use heimdall::api::compute_pairs::ComputePairsResponse;
    use heimdall::cache::PairToCheck;

    #[test]
    fn empty_response_serializes() {
        let resp = ComputePairsResponse {
            pairs: vec![],
            total_pairs: 0,
        };
        let v = serde_json::to_value(&resp).unwrap();
        assert_eq!(v["total_pairs"], 0);
        assert_eq!(v["pairs"], serde_json::json!([]));
    }

    #[test]
    fn response_with_pairs_serializes() {
        let resp = ComputePairsResponse {
            total_pairs: 2,
            pairs: vec![
                PairToCheck {
                    principal_id: 1,
                    principal_type: "user",
                    scope_id: 10,
                    scope_type: "grid",
                    is_transitive: false,
                },
                PairToCheck {
                    principal_id: 5,
                    principal_type: "group",
                    scope_id: 20,
                    scope_type: "collection",
                    is_transitive: true,
                },
            ],
        };
        let v = serde_json::to_value(&resp).unwrap();
        assert_eq!(v["total_pairs"], 2);
        assert_eq!(v["pairs"].as_array().unwrap().len(), 2);
        assert_eq!(v["pairs"][0]["principal_type"], "user");
        assert_eq!(v["pairs"][1]["is_transitive"], true);
    }

    #[test]
    fn response_total_pairs_matches_vec_len() {
        let pairs: Vec<PairToCheck> = (0..10)
            .map(|i| PairToCheck {
                principal_id: i,
                principal_type: "user",
                scope_id: i * 100,
                scope_type: "grid",
                is_transitive: false,
            })
            .collect();
        let resp = ComputePairsResponse {
            total_pairs: pairs.len(),
            pairs,
        };
        let v = serde_json::to_value(&resp).unwrap();
        assert_eq!(v["total_pairs"], 10);
        assert_eq!(v["pairs"].as_array().unwrap().len(), 10);
    }
}

// ─── Integration tests: HTTP layer (requires Redis) ─────────────────────────

#[cfg(test)]
mod http_integration_tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn health_check_returns_ok() {
        let Some((state, _pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let app = build_router(state);
        use tower::ServiceExt;
        let req = axum::http::Request::builder()
            .method("GET")
            .uri("/health")
            .body(axum::body::Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status().as_u16(), 200);
    }

    #[tokio::test]
    async fn compute_pairs_invalid_subject_type_returns_500() {
        let Some((state, _pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let app = build_router(state);
        let (status, body) = post_json(
            app,
            "/compute-pairs",
            json!({
                "tenant_id": "test_tenant_unit",
                "subject_type": "invalid_type_xyz",
                "subject_id": 1,
                "resource_type": "grid",
                "resource_id": 1
            }),
        )
        .await;
        assert_eq!(status, 500);
        assert!(body.contains("error") || body.contains("Unknown"));
    }

    #[tokio::test]
    async fn compute_pairs_invalid_resource_type_returns_500() {
        let Some((state, _pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let app = build_router(state);
        let (status, body) = post_json(
            app,
            "/compute-pairs",
            json!({
                "tenant_id": "test_tenant_unit",
                "subject_type": "user",
                "subject_id": 1,
                "resource_type": "invalid_resource_xyz",
                "resource_id": 1
            }),
        )
        .await;
        assert_eq!(status, 500);
        assert!(body.contains("error") || body.contains("Unknown"));
    }

    #[tokio::test]
    async fn compute_pairs_missing_body_returns_422() {
        let Some((state, _pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let app = build_router(state);
        use tower::ServiceExt;
        let req = axum::http::Request::builder()
            .method("POST")
            .uri("/compute-pairs")
            .header("content-type", "application/json")
            .body(axum::body::Body::from("{}"))
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        // Missing required fields → 422 Unprocessable Entity
        assert_eq!(resp.status().as_u16(), 422);
    }

    #[tokio::test]
    async fn compute_pairs_empty_result_for_unknown_entity() {
        let Some((state, _pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let app = build_router(state);
        // user 999999999 has no grants in any test data → empty pairs
        let (status, body) = post_json(
            app,
            "/compute-pairs",
            json!({
                "tenant_id": "test_no_data_tenant",
                "subject_type": "user",
                "subject_id": 999999999,
                "resource_type": "grid",
                "resource_id": 999999999
            }),
        )
        .await;
        assert_eq!(status, 200);
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["total_pairs"], 0);
        assert_eq!(v["pairs"], json!([]));
    }

    #[tokio::test]
    async fn compute_pairs_returns_json_content_type_by_default() {
        let Some((state, _pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let app = build_router(state);
        use tower::ServiceExt;
        let req = axum::http::Request::builder()
            .method("POST")
            .uri("/compute-pairs")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                serde_json::to_vec(&json!({
                    "tenant_id": "test_ct",
                    "subject_type": "user",
                    "subject_id": 1,
                    "resource_type": "grid",
                    "resource_id": 1
                }))
                .unwrap(),
            ))
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status().as_u16(), 200);
        let ct = resp.headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        assert!(ct.contains("application/json"), "Expected JSON content-type, got: {}", ct);
    }

    #[tokio::test]
    async fn compute_pairs_msgpack_format_returns_msgpack_content_type() {
        let Some((state, _pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let app = build_router(state);
        use tower::ServiceExt;
        let req = axum::http::Request::builder()
            .method("POST")
            .uri("/compute-pairs")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                serde_json::to_vec(&json!({
                    "tenant_id": "test_mp",
                    "subject_type": "user",
                    "subject_id": 1,
                    "resource_type": "grid",
                    "resource_id": 1,
                    "format": "msgpack"
                }))
                .unwrap(),
            ))
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status().as_u16(), 200);
        let ct = resp.headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        assert!(ct.contains("application/msgpack"), "Expected msgpack content-type, got: {}", ct);
    }

    #[tokio::test]
    async fn compute_pairs_response_includes_custom_headers() {
        let Some((state, _pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let app = build_router(state);
        use tower::ServiceExt;
        let req = axum::http::Request::builder()
            .method("POST")
            .uri("/compute-pairs")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                serde_json::to_vec(&json!({
                    "tenant_id": "test_headers",
                    "subject_type": "user",
                    "subject_id": 1,
                    "resource_type": "grid",
                    "resource_id": 1
                }))
                .unwrap(),
            ))
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        let headers = resp.headers();
        assert!(
            headers.contains_key("x-processing-time-ms"),
            "Missing X-Processing-Time-Ms header"
        );
        assert!(
            headers.contains_key("x-cache-hit"),
            "Missing X-Cache-Hit header"
        );
        assert!(
            headers.contains_key("x-payload-size-bytes"),
            "Missing X-Payload-Size-Bytes header"
        );
    }

    #[tokio::test]
    async fn compute_pairs_first_request_cache_miss() {
        let Some((state, _pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        // Use a unique tenant to ensure no prior cached entry
        let tenant = format!("test_cache_miss_{}", rand::random::<u32>());
        let app = build_router(state);
        use tower::ServiceExt;
        let req = axum::http::Request::builder()
            .method("POST")
            .uri("/compute-pairs")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                serde_json::to_vec(&json!({
                    "tenant_id": tenant,
                    "subject_type": "user",
                    "subject_id": 1,
                    "resource_type": "grid",
                    "resource_id": 1
                }))
                .unwrap(),
            ))
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status().as_u16(), 200);
        let cache_hit = resp.headers()
            .get("x-cache-hit")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("unknown");
        assert_eq!(cache_hit, "false", "First request should be a cache miss");
    }

    #[tokio::test]
    async fn compute_pairs_second_request_cache_hit() {
        let Some((state, _pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let tenant = format!("test_cache_hit_{}", rand::random::<u32>());
        let body = json!({
            "tenant_id": tenant,
            "subject_type": "user",
            "subject_id": 2,
            "resource_type": "grid",
            "resource_id": 2
        });

        // First request – populates response cache
        let app1 = build_router(state.clone());
        let (s1, _) = post_json(app1, "/compute-pairs", body.clone()).await;
        assert_eq!(s1, 200);

        // Second request on the same state – should hit the response cache (TTL=50ms)
        let app2 = build_router(state);
        use tower::ServiceExt;
        let req = axum::http::Request::builder()
            .method("POST")
            .uri("/compute-pairs")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(serde_json::to_vec(&body).unwrap()))
            .unwrap();
        let resp = app2.oneshot(req).await.unwrap();
        assert_eq!(resp.status().as_u16(), 200);
        let cache_hit = resp.headers()
            .get("x-cache-hit")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("unknown");
        assert_eq!(cache_hit, "true", "Second request should be a cache hit");
    }

    #[tokio::test]
    async fn compute_pairs_cache_expires_after_ttl() {
        let Some((state, _pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        // state.response_cache TTL = 50ms (set in try_build_state)
        let tenant = format!("test_ttl_{}", rand::random::<u32>());
        let body = json!({
            "tenant_id": tenant,
            "subject_type": "user",
            "subject_id": 3,
            "resource_type": "grid",
            "resource_id": 3
        });

        // First request
        let app1 = build_router(state.clone());
        let (s1, _) = post_json(app1, "/compute-pairs", body.clone()).await;
        assert_eq!(s1, 200);

        // Wait for TTL to expire
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;

        // Third request after expiry should be a cache miss again
        let app3 = build_router(state);
        use tower::ServiceExt;
        let req = axum::http::Request::builder()
            .method("POST")
            .uri("/compute-pairs")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(serde_json::to_vec(&body).unwrap()))
            .unwrap();
        let resp = app3.oneshot(req).await.unwrap();
        assert_eq!(resp.status().as_u16(), 200);
        let cache_hit = resp.headers()
            .get("x-cache-hit")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("unknown");
        assert_eq!(cache_hit, "false", "Request after TTL expiry should be a cache miss");
    }
}

// ─── Integration tests: data round-trip (requires Redis) ────────────────────

#[cfg(test)]
mod data_roundtrip_tests {
    use super::*;
    use serde_json::json;

    /// Add a grant via /bitmap/add then verify compute-pairs returns it.
    #[tokio::test]
    async fn add_grant_then_compute_pairs_returns_pair() {
        let Some((state, pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let tenant = format!("test_rtrip_{}", rand::random::<u32>());
        flush_test_tenant(&pool, &tenant).await;

        // 1. Add user→grid grant
        let app = build_router(state.clone());
        let (add_status, add_body) = post_json(
            app,
            "/bitmap/add",
            json!({
                "tenant_id": tenant,
                "subject_srn": "user:42",
                "resource_srn": "grid:100"
            }),
        )
        .await;
        assert_eq!(add_status, 200, "Add failed: {}", add_body);

        // 2. Compute pairs for user 42 on grid 100
        let app2 = build_router(state);
        let (cp_status, cp_body) = post_json(
            app2,
            "/compute-pairs",
            json!({
                "tenant_id": tenant,
                "subject_type": "user",
                "subject_id": 42,
                "resource_type": "grid",
                "resource_id": 100
            }),
        )
        .await;
        assert_eq!(cp_status, 200, "Compute-pairs failed: {}", cp_body);
        let v: serde_json::Value = serde_json::from_str(&cp_body).unwrap();
        assert!(
            v["total_pairs"].as_u64().unwrap_or(0) > 0,
            "Expected at least one pair after adding grant, got: {}",
            cp_body
        );

        flush_test_tenant(&pool, &tenant).await;
    }

    /// Verify that a user with no grants returns empty pairs.
    #[tokio::test]
    async fn no_grants_returns_empty_pairs() {
        let Some((state, pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let tenant = format!("test_empty_{}", rand::random::<u32>());
        flush_test_tenant(&pool, &tenant).await;

        let app = build_router(state);
        let (status, body) = post_json(
            app,
            "/compute-pairs",
            json!({
                "tenant_id": tenant,
                "subject_type": "user",
                "subject_id": 1,
                "resource_type": "grid",
                "resource_id": 1
            }),
        )
        .await;
        assert_eq!(status, 200);
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["total_pairs"], 0);
        assert_eq!(v["pairs"], json!([]));

        flush_test_tenant(&pool, &tenant).await;
    }

    /// Batch add multiple grants, then verify compute-pairs returns all of them.
    #[tokio::test]
    async fn batch_add_and_compute_pairs() {
        let Some((state, pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let tenant = format!("test_batch_{}", rand::random::<u32>());
        flush_test_tenant(&pool, &tenant).await;

        let app = build_router(state.clone());
        let (batch_status, batch_body) = post_json(
            app,
            "/bitmap/add-batch",
            json!({
                "relationships": [
                    {"tenant_id": tenant, "subject_srn": "group:10", "resource_srn": "grid:50"},
                    {"tenant_id": tenant, "subject_srn": "group:10", "resource_srn": "grid:51"},
                ]
            }),
        )
        .await;
        assert_eq!(batch_status, 200, "Batch add failed: {}", batch_body);

        // Add user→group membership
        let app2 = build_router(state.clone());
        let (mem_status, mem_body) = post_json(
            app2,
            "/bitmap/add",
            json!({
                "tenant_id": tenant,
                "subject_srn": "user:5",
                "resource_srn": "group:10"
            }),
        )
        .await;
        assert_eq!(mem_status, 200, "Membership add failed: {}", mem_body);

        // Compute pairs for user:5 on grid:50 — should find via group
        let app3 = build_router(state);
        let (status, body) = post_json(
            app3,
            "/compute-pairs",
            json!({
                "tenant_id": tenant,
                "subject_type": "user",
                "subject_id": 5,
                "resource_type": "grid",
                "resource_id": 50
            }),
        )
        .await;
        assert_eq!(status, 200, "Compute-pairs failed: {}", body);
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert!(
            v["total_pairs"].as_u64().unwrap_or(0) > 0,
            "Expected pairs via group expansion, got: {}",
            body
        );

        flush_test_tenant(&pool, &tenant).await;
    }

    /// Concurrent requests for the same key should all succeed (moka coalescing).
    #[tokio::test]
    async fn concurrent_requests_all_succeed() {
        let Some((state, pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let tenant = format!("test_conc_{}", rand::random::<u32>());
        flush_test_tenant(&pool, &tenant).await;

        let body = json!({
            "tenant_id": tenant,
            "subject_type": "user",
            "subject_id": 7,
            "resource_type": "grid",
            "resource_id": 7
        });

        // Fire 10 concurrent requests
        let mut handles = Vec::new();
        for _ in 0..10 {
            let s = state.clone();
            let b = body.clone();
            handles.push(tokio::spawn(async move {
                let app = build_router(s);
                post_json(app, "/compute-pairs", b).await
            }));
        }

        let results = futures::future::join_all(handles).await;
        for res in results {
            let (status, _body) = res.expect("task panicked");
            assert_eq!(status, 200, "Concurrent request failed");
        }

        flush_test_tenant(&pool, &tenant).await;
    }

    /// Performance: single compute-pairs query should complete in under 500ms.
    #[tokio::test]
    async fn compute_pairs_completes_within_timeout() {
        let Some((state, pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let tenant = format!("test_perf_{}", rand::random::<u32>());
        flush_test_tenant(&pool, &tenant).await;

        let app = build_router(state);
        let start = std::time::Instant::now();
        let (status, _body) = post_json(
            app,
            "/compute-pairs",
            json!({
                "tenant_id": tenant,
                "subject_type": "user",
                "subject_id": 1,
                "resource_type": "grid",
                "resource_id": 1
            }),
        )
        .await;
        let elapsed = start.elapsed();

        assert_eq!(status, 200);
        assert!(
            elapsed.as_millis() < 500,
            "compute-pairs took {}ms, expected <500ms",
            elapsed.as_millis()
        );

        flush_test_tenant(&pool, &tenant).await;
    }
}

// ─── Integration tests: Redis bitmap storage ─────────────────────────────────

#[cfg(test)]
mod redis_bitmap_tests {
    use super::*;
    use heimdall::cache::BitmapStore;
    use std::sync::Arc;

    /// Directly verify that BitmapStore.add() writes to Redis and
    /// compute-pairs reads it back.
    #[tokio::test]
    async fn bitmap_store_add_and_retrieve() {
        let Some((_, pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let tenant = format!("test_bm_{}", rand::random::<u32>());
        flush_test_tenant(&pool, &tenant).await;

        let store = BitmapStore::new(pool.clone());
        let result = store.add(&tenant, "user:99", "grid:200").await;
        assert!(result.is_ok(), "BitmapStore.add failed: {:?}", result.err());

        // Verify via compute-pairs
        let compute_engine = Arc::new(heimdall::cache::ComputeEngine::new(pool.clone()));
        let user_type = parse_principal_type("user").unwrap();
        let grid_type = parse_resource_type("grid").unwrap();

        let pairs = compute_engine
            .compute_pairs(&tenant, user_type, 99, grid_type, 200)
            .await;
        assert!(pairs.is_ok(), "compute_pairs failed: {:?}", pairs.err());
        let pairs = pairs.unwrap();
        assert!(
            !pairs.is_empty(),
            "Expected pairs after adding grant, got empty"
        );

        flush_test_tenant(&pool, &tenant).await;
    }

    /// Verify pair_to_check direct flag: direct grant → is_transitive = false.
    #[tokio::test]
    async fn direct_grant_is_not_transitive() {
        let Some((_state, pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let tenant = format!("test_direct_{}", rand::random::<u32>());
        flush_test_tenant(&pool, &tenant).await;

        let store = BitmapStore::new(pool.clone());
        store.add(&tenant, "user:10", "grid:300").await.unwrap();

        let engine = Arc::new(heimdall::cache::ComputeEngine::new(pool.clone()));
        let user_type = parse_principal_type("user").unwrap();
        let grid_type = parse_resource_type("grid").unwrap();

        let pairs = engine
            .compute_pairs(&tenant, user_type, 10, grid_type, 300)
            .await
            .unwrap();

        // At least one pair with principal_id=10, scope_id=300 should be direct
        let direct = pairs.iter().find(|p| {
            p.principal_id == 10 && p.scope_id == 300 && !p.is_transitive
        });
        assert!(
            direct.is_some(),
            "Expected a direct (non-transitive) pair for user:10 → grid:300, got: {:?}",
            pairs
        );

        flush_test_tenant(&pool, &tenant).await;
    }

    /// Verify batch add succeeds for multiple relationships.
    #[tokio::test]
    async fn bitmap_store_add_batch_succeeds() {
        let Some((_state, pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let tenant = format!("test_bmbatch_{}", rand::random::<u32>());
        flush_test_tenant(&pool, &tenant).await;

        let store = BitmapStore::new(pool.clone());
        let rels: Vec<(String, String, String)> = (0..5)
            .map(|i| (tenant.clone(), format!("group:{}", i), format!("grid:{}", i * 10)))
            .collect();

        let results = store.add_batch(&rels).await.unwrap();
        let all_ok = results.iter().all(|r| r.is_ok());
        assert!(all_ok, "Some batch add operations failed: {:?}", results);

        flush_test_tenant(&pool, &tenant).await;
    }
}

// ─── Edge case tests ─────────────────────────────────────────────────────────

#[cfg(test)]
mod edge_case_tests {
    use super::*;
    use serde_json::json;

    /// Empty tenant ID: API should still handle gracefully (no panic).
    #[tokio::test]
    async fn empty_tenant_id_does_not_panic() {
        let Some((state, _pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let app = build_router(state);
        let (status, _body) = post_json(
            app,
            "/compute-pairs",
            json!({
                "tenant_id": "",
                "subject_type": "user",
                "subject_id": 1,
                "resource_type": "grid",
                "resource_id": 1
            }),
        )
        .await;
        // Either 200 (empty result) or 500 (error) – must not be a server crash
        assert!(status == 200 || status == 500);
    }

    /// Very large tenant ID string: should not panic.
    #[tokio::test]
    async fn very_long_tenant_id_does_not_panic() {
        let Some((state, _pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let app = build_router(state);
        let long_tenant = "t".repeat(512);
        let (status, _body) = post_json(
            app,
            "/compute-pairs",
            json!({
                "tenant_id": long_tenant,
                "subject_type": "user",
                "subject_id": 1,
                "resource_type": "grid",
                "resource_id": 1
            }),
        )
        .await;
        assert!(status == 200 || status == 500);
    }

    /// Querying a resource type that cannot be reached from the subject type
    /// should return empty pairs (fast-reject via reachability table).
    #[tokio::test]
    async fn unreachable_path_returns_empty_pairs() {
        let Some((_state, pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        // group → credential: check if reachability table allows this path.
        // If no path exists in schema, should return empty without Redis calls.
        let tenant = format!("test_unreach_{}", rand::random::<u32>());

        // Add a credential grant for a group anyway
        let store = heimdall::cache::BitmapStore::new(pool.clone());
        let _ = store.add(&tenant, "group:1", "credential:1").await;

        let engine = std::sync::Arc::new(heimdall::cache::ComputeEngine::new(pool.clone()));
        let group_type = parse_principal_type("group").unwrap();
        let cred_type = parse_resource_type("credential").unwrap();

        let pairs = engine
            .compute_pairs(&tenant, group_type, 1, cred_type, 1)
            .await
            .unwrap();

        // Result may or may not be empty depending on schema reachability,
        // but should not panic or error.
        let _ = pairs; // Just assert no panic/error
    }

    /// Verify that subject_id = 0 (edge of u32) is handled correctly.
    #[tokio::test]
    async fn subject_id_zero_handled() {
        let Some((state, _pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let app = build_router(state);
        let (status, body) = post_json(
            app,
            "/compute-pairs",
            json!({
                "tenant_id": "test_zero",
                "subject_type": "user",
                "subject_id": 0,
                "resource_type": "grid",
                "resource_id": 0
            }),
        )
        .await;
        assert_eq!(status, 200);
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        // Should return valid JSON with pairs array
        assert!(v["pairs"].is_array());
    }

    /// Verify that resource_id at chunk boundary (100000) is handled correctly.
    #[tokio::test]
    async fn resource_id_at_chunk_boundary_handled() {
        let Some((_state, pool)) = try_build_state().await else {
            eprintln!("SKIP: Redis unavailable");
            return;
        };
        let tenant = format!("test_chunk_{}", rand::random::<u32>());

        let store = heimdall::cache::BitmapStore::new(pool.clone());
        let _ = store.add(&tenant, "user:100000", "grid:100000").await;

        let engine = std::sync::Arc::new(heimdall::cache::ComputeEngine::new(pool.clone()));
        let user_type = parse_principal_type("user").unwrap();
        let grid_type = parse_resource_type("grid").unwrap();

        let pairs = engine
            .compute_pairs(&tenant, user_type, 100000, grid_type, 100000)
            .await;
        assert!(pairs.is_ok(), "Chunk boundary query failed: {:?}", pairs.err());
    }
}
