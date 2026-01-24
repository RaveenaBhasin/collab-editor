mod handlers;

use axum::{routing::get, Router};
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use tokio::sync::broadcast;
use tower_http::trace::TraceLayer;

/// Application state shared across all handlers
///
/// Q: Why Arc<AppState> instead of just AppState?
/// A: Axum clones state for each request. Arc makes cloning cheap (just
///    incrementing reference count) instead of copying all data.
///
/// Q: Why is this pattern important?
/// A: This is THE pattern for shared state in async web apps:
///    - Database pools, caches, config all go here
///    - Used in Axum, Actix-web, and most Rust web frameworks
pub struct AppState {
    /// Broadcast channel for sending messages to all connected clients
    /// Q: Why broadcast instead of mpsc?
    /// A: mpsc is single-consumer. broadcast allows multiple subscribers,
    ///    which is exactly what we need for "send to all clients"
    pub tx: broadcast::Sender<String>,

    /// Track number of connected clients
    pub connection_count: AtomicUsize,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing (structured logging)
    tracing_subscriber::fmt::init();

    // Create broadcast channel with capacity 100
    // Q: What happens if channel is full?
    // A: Oldest messages are dropped (lagging receivers miss them)
    //    For real-time collab, this is usually fine - we care about latest state
    let (tx, _rx) = broadcast::channel(100);

    // Create shared application state
    let state = Arc::new(AppState {
        tx,
        connection_count: AtomicUsize::new(0),
    });

    // Build Axum router
    // Q: What does Router::new() vs Router::with_state() do?
    // A: with_state() makes state available to all handlers via State extractor
    //    This is dependency injection, Axum style
    let app = Router::new()
        // HTTP GET /ws upgrades to WebSocket
        .route("/ws", get(handlers::websocket::ws_handler))
        // Health check endpoint
        .route("/health", get(health_check)) 
        // Attach shared state to all routes
        .with_state(state)
        // Add request tracing middleware
        // Q: What's middleware?
        // A: Code that runs before/after handlers. TraceLayer logs all requests.
        //    Tower middleware is composable - stack multiple layers.
        .layer(TraceLayer::new_for_http());

    
    // Bind to address and serve
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080").await?;
    tracing::info!("Server listening on http://127.0.0.1:8080");
    tracing::info!("WebSocket endpoint: ws://127.0.0.1:8080/ws");

    // Q: What does axum::serve do differently than our v0.1 accept loop?
    // A: It handles HTTP protocol, request parsing, routing, and response
    //    formatting. Our v0.1 was raw TCP - no HTTP at all.
    axum::serve(listener, app).await?;

    Ok(())
}

/// Simple health check endpoint
///
/// Q: Why have a health check?
/// A: Load balancers, Kubernetes, monitoring systems all use health endpoints
///    to know if your service is alive and ready for traffic.
async fn health_check() -> &'static str {
    "OK"
}
