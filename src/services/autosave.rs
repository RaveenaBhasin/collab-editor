use async_trait::async_trait;
use std::any::Any;
use std::sync::Arc;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

use super::Service;
use crate::AppState;

/// AutoSave service - periodically saves document snapshots
///
/// Q: Why a separate service for autosave?
/// A: Separation of concerns:
///    - WebSocket handles real-time ops
///    - AutoSave handles persistence scheduling
///    - Each can be configured/scaled independently
///
/// Pattern: Background worker service
/// Used for: Batch processing, scheduled tasks, cleanup jobs
pub struct AutoSaveService {
    state: Arc<AppState>,
    interval: Duration,
}

impl AutoSaveService {
    pub fn new(state: Arc<AppState>, interval: Duration) -> Self {
        Self { state, interval }
    }

    /// Perform autosave for all documents
    async fn perform_autosave(&self) {
        let documents = self.state.documents.list_documents();
        let count = documents.len();

        if count > 0 {
            tracing::debug!(
                service = "AutoSave",
                document_count = count,
                "Performing autosave"
            );

            // In a real implementation, this would:
            // 1. Serialize document state
            // 2. Write to database or file system
            // 3. Update last_saved timestamp
            //
            // For now, just log that we would save
            for doc in documents {
                tracing::trace!(
                    document_id = %doc.id,
                    version = doc.version,
                    "Would save document"
                );
            }
        }
    }
}

#[async_trait]
impl Service for AutoSaveService {
    fn name(&self) -> &'static str {
        "AutoSave"
    }

    async fn start(&self, cancellation_token: CancellationToken) -> anyhow::Result<()> {
        tracing::info!(
            service = self.name(),
            interval_secs = self.interval.as_secs(),
            "Service started"
        );

        // Main service loop
        // Q: Why use tokio::select! here?
        // A: Need to either:
        //    1. Perform autosave when interval elapses
        //    2. Exit immediately when cancelled
        //    select! lets us race these two futures
        let mut interval = tokio::time::interval(self.interval);

        loop {
            tokio::select! {
                // Check for cancellation
                _ = cancellation_token.cancelled() => {
                    tracing::info!(service = self.name(), "Received shutdown signal");
                    break;
                }
                // Perform periodic autosave
                _ = interval.tick() => {
                    self.perform_autosave().await;
                }
            }
        }

        // Final save before shutdown
        tracing::info!(service = self.name(), "Performing final save before shutdown");
        self.perform_autosave().await;

        tracing::info!(service = self.name(), "Service stopped");
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
