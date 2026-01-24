use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::IntoResponse,
};
use futures::{SinkExt, StreamExt};
use std::sync::Arc;

use crate::AppState;

/// WebSocket upgrade handler
///
/// Q: Why does this return `impl IntoResponse` instead of a concrete type?
/// A: Axum handlers return types that implement IntoResponse. The WebSocketUpgrade
///    handles the HTTP upgrade handshake, then calls our callback with the socket.
pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    // on_upgrade is called after the HTTP upgrade handshake completes
    // Q: Why pass state into the closure?
    // A: The closure needs to own the state since it runs after handler returns
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

/// Handle an individual WebSocket connection
///
/// Q: What's the difference between this and the TCP handler in v0.1?
/// A: WebSocket provides message framing, ping/pong, and works over HTTP.
///    TCP was raw bytes - we'd have to implement our own protocol.
async fn handle_socket(socket: WebSocket, state: Arc<AppState>) {
    // Split socket into sender and receiver halves
    // Q: Why split the socket?
    // A: Allows concurrent reading and writing. One task reads, another writes.
    //    This is a common pattern for bidirectional communication.
    let (mut sender, mut receiver) = socket.split();

    // Subscribe to broadcast channel for receiving messages from other clients
    // Q: What's a broadcast channel?
    // A: Multiple receivers can subscribe. When sender sends, all receivers get it.
    //    Perfect for chat/collab where one message goes to all clients.
    let mut rx = state.tx.subscribe();

    // Increment connection count
    let count = state.connection_count.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    tracing::info!("Client connected. Total connections: {}", count);

    // Task 1: Forward broadcast messages to this client's WebSocket
    // Q: Why spawn a separate task for sending?
    // A: So we can receive messages concurrently. Without this, we'd have to
    //    alternate between checking for incoming messages and broadcast messages.
    let mut send_task = tokio::spawn(async move {
        while let Ok(msg) = rx.recv().await {
            if sender.send(Message::Text(msg.into())).await.is_err() {
                break; // Client disconnected
            }
        }
    });

    // Task 2: Receive messages from this client and broadcast to all
    let tx = state.tx.clone();
    let mut recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = receiver.next().await {
            match msg {
                Message::Text(text) => {
                    tracing::info!("Received: {}", text);
                    // Broadcast to all subscribers (including sender)
                    // Q: What if no one is subscribed?
                    // A: send() returns error, but we ignore it - that's fine
                    let _ = tx.send(text.to_string());
                }
                Message::Close(_) => {
                    tracing::info!("Client sent close frame");
                    break;
                }
                _ => {} // Ignore binary, ping, pong (axum handles ping/pong)
            }
        }
    });

    // Wait for either task to complete (client disconnect or error)
    // Q: Why use tokio::select! here?
    // A: We want to clean up when EITHER task finishes. If recv finishes
    //    (client disconnected), we should stop send task, and vice versa.
    tokio::select! {
        _ = &mut send_task => {
            recv_task.abort();
        }
        _ = &mut recv_task => {
            send_task.abort();
        }
    }

    // Decrement connection count
    let count = state.connection_count.fetch_sub(1, std::sync::atomic::Ordering::SeqCst) - 1;
    tracing::info!("Client disconnected. Total connections: {}", count);
}
