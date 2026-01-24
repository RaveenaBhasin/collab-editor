mod handlers;
mod models;
mod monitor;
mod services;
mod state;

use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use std::time::Duration;

use monitor::ServiceMonitor;
use services::{AutoSaveService, PresenceService, WebSocketService};
use state::DocumentStore;

/// Application state shared across all handlers and services
pub struct AppState {
    pub documents: DocumentStore,
    pub connection_count: AtomicUsize,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing with structured logging
    tracing_subscriber::fmt()
        .with_target(true)
        .with_level(true)
        .init();

    tracing::info!("Starting Collaborative Editor v0.4");

    // Create shared application state
    let state = Arc::new(AppState {
        documents: DocumentStore::new(),
        connection_count: AtomicUsize::new(0),
    });

    // Create default document for testing
    let default_doc_id = state.documents.create_document("Untitled".to_string());
    tracing::info!(document_id = %default_doc_id, "Created default document");

    // Create service monitor
    // Q: Why ServiceMonitor?
    // A: Centralized lifecycle management:
    //    - Start all services
    //    - Coordinate graceful shutdown
    //    - Aggregate health checks
    let mut monitor = ServiceMonitor::new();

    // Create and register services
    // Q: Why separate services?
    // A: Separation of concerns:
    //    - WebSocket: HTTP/WS server
    //    - AutoSave: Periodic persistence
    //    - Presence: User tracking
    //    Each can be configured, scaled, tested independently
    let websocket_service = Arc::new(WebSocketService::new(
        state.clone(),
        "127.0.0.1:8080".to_string(),
    ));

    let autosave_service = Arc::new(AutoSaveService::new(
        state.clone(),
        Duration::from_secs(30), // Save every 30 seconds
    ));

    let presence_service = Arc::new(PresenceService::new(
        Duration::from_secs(60),  // Presence timeout
        Duration::from_secs(10),  // Cleanup interval
    ));

    // Start all services
    // Q: Why start in this order?
    // A: Dependencies matter:
    //    1. Presence first (stateless, no deps)
    //    2. AutoSave (needs documents)
    //    3. WebSocket last (exposes HTTP, needs everything ready)
    monitor.start_service(presence_service).await?;
    monitor.start_service(autosave_service).await?;
    monitor.start_service(websocket_service).await?;

    tracing::info!("All services started");
    tracing::info!("Server: http://127.0.0.1:8080");
    tracing::info!("API: GET/POST /documents, GET/DELETE /documents/:id");
    tracing::info!("WebSocket: /documents/:id/ws");

    // Wait for shutdown signal (Ctrl+C)
    // Q: Why handle signals explicitly?
    // A: Graceful shutdown requires:
    //    1. Stop accepting new connections
    //    2. Complete in-flight requests
    //    3. Save state
    //    4. Close resources cleanly
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {
            tracing::info!("Received Ctrl+C, initiating shutdown");
        }
    }

    // Graceful shutdown
    monitor.shutdown().await;

    tracing::info!("Shutdown complete");
    Ok(())
}
