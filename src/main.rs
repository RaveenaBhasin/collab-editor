mod handlers;
mod models;
mod state;

use axum::{
    extract::{Path, State},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use tower_http::trace::TraceLayer;
use uuid::Uuid;

use state::DocumentStore;

/// Application state shared across all handlers
///
/// Q: Why Arc<AppState> instead of just AppState?
/// A: Axum clones state for each request. Arc makes cloning cheap (just
///    incrementing reference count) instead of copying all data.
///
/// Version 0.3 changes:
/// - Added DocumentStore for multi-document support
/// - Each document has its own broadcast channel (inside DocumentStore)
pub struct AppState {
    /// Document storage with per-document broadcasts
    pub documents: DocumentStore,

    /// Track number of connected clients (global)
    pub connection_count: AtomicUsize,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    // Create shared application state with document store
    let state = Arc::new(AppState {
        documents: DocumentStore::new(),
        connection_count: AtomicUsize::new(0),
    });

    // Create a default document for testing
    let default_doc_id = state.documents.create_document("Untitled".to_string());
    tracing::info!("Created default document: {}", default_doc_id);

    // Build Axum router with document management endpoints
    let app = Router::new()
        // Document management (REST API)
        .route("/documents", get(list_documents).post(create_document))
        .route("/documents/:id", get(get_document).delete(delete_document))
        // WebSocket for real-time collaboration on a specific document
        .route("/documents/:id/ws", get(handlers::websocket::ws_handler))
        // Health check
        .route("/health", get(health_check))
        .with_state(state)
        .layer(TraceLayer::new_for_http());

    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080").await?;
    tracing::info!("Server listening on http://127.0.0.1:8080");
    tracing::info!("API: GET/POST /documents, GET/DELETE /documents/{{id}}");
    tracing::info!("WebSocket: /documents/{{id}}/ws");

    axum::serve(listener, app).await?;

    Ok(())
}

// === REST API Handlers ===

/// List all documents
async fn list_documents(State(state): State<Arc<AppState>>) -> Json<Vec<models::DocumentSnapshot>> {
    Json(state.documents.list_documents())
}

/// Create a new document
#[derive(Deserialize)]
struct CreateDocumentRequest {
    title: String,
}

#[derive(Serialize)]
struct CreateDocumentResponse {
    id: Uuid,
}

async fn create_document(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateDocumentRequest>,
) -> Json<CreateDocumentResponse> {
    let id = state.documents.create_document(req.title);
    Json(CreateDocumentResponse { id })
}

/// Get a specific document
async fn get_document(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<models::DocumentSnapshot>, (axum::http::StatusCode, String)> {
    state
        .documents
        .get_snapshot(&id)
        .map(Json)
        .ok_or((axum::http::StatusCode::NOT_FOUND, "Document not found".to_string()))
}

/// Delete a document
async fn delete_document(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> axum::http::StatusCode {
    if state.documents.delete_document(&id) {
        axum::http::StatusCode::NO_CONTENT
    } else {
        axum::http::StatusCode::NOT_FOUND
    }
}

/// Health check
async fn health_check(State(state): State<Arc<AppState>>) -> String {
    format!(
        "OK - {} documents, {} connections",
        state.documents.count(),
        state.connection_count.load(std::sync::atomic::Ordering::Relaxed)
    )
}
