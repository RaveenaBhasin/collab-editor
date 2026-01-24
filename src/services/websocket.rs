use async_trait::async_trait;
use axum::{routing::get, Router};
use std::any::Any;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;
use tower_http::cors::{Any as CorsAny, CorsLayer};
use tower_http::trace::TraceLayer;

use super::Service;
use crate::handlers;
use crate::AppState;

/// WebSocket service for real-time collaboration
///
/// Q: Why wrap the HTTP server in a Service?
/// A: Uniform lifecycle management:
///    - Starts with other services
///    - Graceful shutdown via CancellationToken
///    - Health checks integrated with service monitor
pub struct WebSocketService {
    state: Arc<AppState>,
    bind_addr: String,
}

impl WebSocketService {
    pub fn new(state: Arc<AppState>, bind_addr: String) -> Self {
        Self { state, bind_addr }
    }

    fn build_router(&self) -> Router {
        // CORS configuration for frontend access
        let cors = CorsLayer::new()
            .allow_origin(CorsAny)
            .allow_methods(CorsAny)
            .allow_headers(CorsAny);

        Router::new()
            .route("/documents", get(handlers::http::list_documents).post(handlers::http::create_document))
            .route("/documents/:id", get(handlers::http::get_document).delete(handlers::http::delete_document))
            .route("/documents/:id/ws", get(handlers::websocket::ws_handler))
            .route("/health", get(handlers::http::health_check))
            .with_state(self.state.clone())
            .layer(cors)
            .layer(TraceLayer::new_for_http())
    }
}

#[async_trait]
impl Service for WebSocketService {
    fn name(&self) -> &'static str {
        "WebSocket"
    }

    async fn start(&self, cancellation_token: CancellationToken) -> anyhow::Result<()> {
        let app = self.build_router();
        let listener = tokio::net::TcpListener::bind(&self.bind_addr).await?;

        tracing::info!(
            service = self.name(),
            addr = %self.bind_addr,
            "Service started"
        );

        // Serve with graceful shutdown
        // Q: How does graceful shutdown work?
        // A: axum::serve returns when either:
        //    1. with_graceful_shutdown future completes (cancellation)
        //    2. Server encounters fatal error
        //    Existing connections are allowed to complete.
        axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                cancellation_token.cancelled().await;
                tracing::info!("WebSocket service received shutdown signal");
            })
            .await?;

        tracing::info!(service = self.name(), "Service stopped");
        Ok(())
    }

    fn is_healthy(&self) -> bool {
        // Could check connection count, memory usage, etc.
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
