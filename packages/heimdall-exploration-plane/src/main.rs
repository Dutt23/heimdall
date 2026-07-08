//! Heimdall Exploration Plane Service
//!
//! Tile-based exploration API for billion-scale graph visualization
//! Per billion-arch-redesign.md and billion-scale-architrcture-datastore.md

use heimdall_exploration_plane::api::{build_router, create_default_state};
use std::net::SocketAddr;
use tracing_subscriber;

#[tokio::main]
async fn main() {
    // Initialize logging
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("heimdall_exploration_plane=debug".parse().unwrap()),
        )
        .init();

    // Create application state
    let state = create_default_state();

    // Build router
    let app = build_router(state);

    // Bind to socket
    let addr = SocketAddr::from(([127, 0, 0, 1], 5003));
    tracing::info!("Starting exploration plane service on {}", addr);

    // Create server
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind to socket");

    // Run server
    axum::serve(listener, app)
        .await
        .expect("Server error");
}
