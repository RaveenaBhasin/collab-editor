use axum::{
    extract::{Path, State},
    Json,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

use crate::models::DocumentSnapshot;
use crate::AppState;

/// List all documents
pub async fn list_documents(State(state): State<Arc<AppState>>) -> Json<Vec<DocumentSnapshot>> {
    Json(state.documents.list_documents())
}

/// Create a new document
#[derive(Deserialize)]
pub struct CreateDocumentRequest {
    pub title: String,
}

#[derive(Serialize)]
pub struct CreateDocumentResponse {
    pub id: Uuid,
}

pub async fn create_document(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateDocumentRequest>,
) -> Json<CreateDocumentResponse> {
    let id = state.documents.create_document(req.title);
    Json(CreateDocumentResponse { id })
}

/// Get a specific document
pub async fn get_document(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<DocumentSnapshot>, (axum::http::StatusCode, String)> {
    state
        .documents
        .get_snapshot(&id)
        .map(Json)
        .ok_or((axum::http::StatusCode::NOT_FOUND, "Document not found".to_string()))
}

/// Delete a document
pub async fn delete_document(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> axum::http::StatusCode {
    if state.documents.delete_document(&id) {
        axum::http::StatusCode::NO_CONTENT
    } else {
        axum::http::StatusCode::NOT_FOUND
    }
}

/// Health check with service status
pub async fn health_check(State(state): State<Arc<AppState>>) -> String {
    format!(
        "OK - {} documents, {} connections",
        state.documents.count(),
        state.connection_count.load(std::sync::atomic::Ordering::Relaxed)
    )
}
