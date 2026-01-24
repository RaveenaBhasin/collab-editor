use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    response::IntoResponse,
};
use futures::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

use crate::models::{Operation, OperationType};
use crate::AppState;

/// Client message types
///
/// Q: Why use tagged enums with serde?
/// A: Produces clean JSON like {"type": "Insert", "position": 0, "text": "hi"}
///    Easy to extend with new message types.
#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
pub enum ClientMessage {
    /// Insert text at position
    Insert { position: usize, text: String },
    /// Delete text at position with length
    Delete { position: usize, length: usize },
    /// Request full document content
    Sync,
}

/// Server message types
#[derive(Debug, Serialize)]
#[serde(tag = "type")]
pub enum ServerMessage {
    /// Sent on connection with client's assigned ID
    Connected {
        client_id: Uuid,
    },
    /// Full document sync
    Sync {
        content: String,
        version: u64,
    },
    /// Operation applied by another client
    Operation {
        op: OperationPayload,
    },
    /// Error message
    Error {
        message: String,
    },
}

/// Operation payload matching frontend expected format
#[derive(Debug, Serialize)]
pub struct OperationPayload {
    /// Client that originated this operation (for filtering echoes)
    pub client_id: Uuid,
    #[serde(rename = "Insert", skip_serializing_if = "Option::is_none")]
    pub insert: Option<InsertOp>,
    #[serde(rename = "Delete", skip_serializing_if = "Option::is_none")]
    pub delete: Option<DeleteOp>,
}

#[derive(Debug, Serialize)]
pub struct InsertOp {
    pub position: usize,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct DeleteOp {
    pub position: usize,
    pub length: usize,
}

/// WebSocket upgrade handler for a specific document
///
/// Version 0.3: Now takes document ID from path parameter
pub async fn ws_handler(
    ws: WebSocketUpgrade,
    Path(document_id): Path<Uuid>,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    // Verify document exists before upgrading
    if state.documents.get_document(&document_id).is_none() {
        return (axum::http::StatusCode::NOT_FOUND, "Document not found").into_response();
    }

    ws.on_upgrade(move |socket| handle_socket(socket, document_id, state))
        .into_response()
}

/// Handle WebSocket connection for a specific document
async fn handle_socket(socket: WebSocket, document_id: Uuid, state: Arc<AppState>) {
    let (mut sender, mut receiver) = socket.split();

    // Generate client ID for this connection
    let client_id = Uuid::new_v4();

    // Subscribe to this document's broadcast channel
    let mut rx = match state.documents.subscribe(&document_id) {
        Some(rx) => rx,
        None => {
            tracing::error!("Document {} not found for subscription", document_id);
            return;
        }
    };

    // Increment connection count
    let count = state.connection_count.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    tracing::info!(
        "Client {} connected to document {}. Total connections: {}",
        client_id, document_id, count
    );

    // Send client ID first so frontend can filter its own operations
    let connected_msg = ServerMessage::Connected { client_id };
    if let Ok(json) = serde_json::to_string(&connected_msg) {
        let _ = sender.send(Message::Text(json.into())).await;
    }

    // Send initial document state
    if let Some(doc) = state.documents.get_document(&document_id) {
        let sync_msg = ServerMessage::Sync {
            content: doc.content(),
            version: doc.version(),
        };
        if let Ok(json) = serde_json::to_string(&sync_msg) {
            let _ = sender.send(Message::Text(json.into())).await;
        }
    }

    // Task 1: Forward document operations to this client
    let mut send_task = tokio::spawn(async move {
        while let Ok(operation) = rx.recv().await {
            let payload = operation_to_payload(&operation);
            let server_msg = ServerMessage::Operation { op: payload };
            if let Ok(json) = serde_json::to_string(&server_msg) {
                if sender.send(Message::Text(json.into())).await.is_err() {
                    break;
                }
            }
        }
    });

    // Task 2: Receive operations from this client
    let state_clone = state.clone();
    let mut recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = receiver.next().await {
            match msg {
                Message::Text(text) => {
                    if let Err(e) = handle_client_message(
                        &text,
                        document_id,
                        client_id,
                        &state_clone,
                    ) {
                        tracing::warn!("Error handling message: {}", e);
                    }
                }
                Message::Close(_) => {
                    tracing::info!("Client {} sent close frame", client_id);
                    break;
                }
                _ => {}
            }
        }
    });

    tokio::select! {
        _ = &mut send_task => {
            recv_task.abort();
        }
        _ = &mut recv_task => {
            send_task.abort();
        }
    }

    let count = state.connection_count.fetch_sub(1, std::sync::atomic::Ordering::SeqCst) - 1;
    tracing::info!(
        "Client {} disconnected from document {}. Total connections: {}",
        client_id, document_id, count
    );
}

/// Process a client message and apply operations
fn handle_client_message(
    text: &str,
    document_id: Uuid,
    client_id: Uuid,
    state: &Arc<AppState>,
) -> Result<(), String> {
    let msg: ClientMessage = serde_json::from_str(text)
        .map_err(|e| format!("Invalid JSON: {}", e))?;

    match msg {
        ClientMessage::Insert { position, text } => {
            let doc = state.documents.get_document(&document_id)
                .ok_or("Document not found")?;
            let version = doc.version();

            let operation = Operation::insert(
                document_id,
                client_id,
                position,
                text,
                version + 1,
            );

            state.documents.apply_and_broadcast(operation)
                .map_err(|e| format!("Apply failed: {}", e))?;
        }
        ClientMessage::Delete { position, length } => {
            let doc = state.documents.get_document(&document_id)
                .ok_or("Document not found")?;
            let version = doc.version();

            let operation = Operation::delete(
                document_id,
                client_id,
                position,
                length,
                version + 1,
            );

            state.documents.apply_and_broadcast(operation)
                .map_err(|e| format!("Apply failed: {}", e))?;
        }
        ClientMessage::Sync => {
            // Sync is handled separately (would need sender reference)
            tracing::info!("Sync requested by client {}", client_id);
        }
    }

    Ok(())
}

/// Convert Operation to wire format
fn operation_to_payload(op: &Operation) -> OperationPayload {
    match &op.op_type {
        OperationType::Insert { position, text } => OperationPayload {
            client_id: op.client_id,
            insert: Some(InsertOp {
                position: *position,
                text: text.clone(),
            }),
            delete: None,
        },
        OperationType::Delete { position, length } => OperationPayload {
            client_id: op.client_id,
            insert: None,
            delete: Some(DeleteOp {
                position: *position,
                length: *length,
            }),
        },
    }
}
