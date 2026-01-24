use async_trait::async_trait;
use dashmap::DashMap;
use std::any::Any;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::Service;

/// User presence information
#[derive(Debug, Clone)]
pub struct UserPresence {
    pub user_id: Uuid,
    pub document_id: Uuid,
    pub last_seen: Instant,
    pub cursor_position: Option<usize>,
}

/// Presence service - tracks which users are active in which documents
///
/// Q: Why a separate service for presence?
/// A: Presence needs different update patterns:
///    - High frequency updates (cursor movement)
///    - Periodic cleanup of stale presence
///    - Independent scaling from document operations
///
/// Pattern: Stateful background service with periodic cleanup
pub struct PresenceService {
    /// Active users indexed by user_id
    users: Arc<DashMap<Uuid, UserPresence>>,
    /// Timeout after which presence is considered stale
    timeout: Duration,
    /// How often to check for stale presence
    cleanup_interval: Duration,
}

impl PresenceService {
    pub fn new(timeout: Duration, cleanup_interval: Duration) -> Self {
        Self {
            users: Arc::new(DashMap::new()),
            timeout,
            cleanup_interval,
        }
    }

    /// Get the presence store (for sharing with handlers)
    pub fn presence_store(&self) -> Arc<DashMap<Uuid, UserPresence>> {
        self.users.clone()
    }

    /// Update user presence
    pub fn update_presence(&self, user_id: Uuid, document_id: Uuid, cursor_position: Option<usize>) {
        self.users.insert(
            user_id,
            UserPresence {
                user_id,
                document_id,
                last_seen: Instant::now(),
                cursor_position,
            },
        );
    }

    /// Remove user presence
    pub fn remove_presence(&self, user_id: &Uuid) {
        self.users.remove(user_id);
    }

    /// Get all users in a document
    pub fn users_in_document(&self, document_id: &Uuid) -> Vec<UserPresence> {
        self.users
            .iter()
            .filter(|entry| &entry.value().document_id == document_id)
            .map(|entry| entry.value().clone())
            .collect()
    }

    /// Clean up stale presence entries
    fn cleanup_stale(&self) -> usize {
        let now = Instant::now();
        let timeout = self.timeout;

        // Collect stale user IDs
        let stale: Vec<Uuid> = self
            .users
            .iter()
            .filter(|entry| now.duration_since(entry.value().last_seen) > timeout)
            .map(|entry| entry.key().clone())
            .collect();

        let count = stale.len();

        // Remove stale entries
        for user_id in stale {
            self.users.remove(&user_id);
            tracing::debug!(user_id = %user_id, "Removed stale presence");
        }

        count
    }
}

#[async_trait]
impl Service for PresenceService {
    fn name(&self) -> &'static str {
        "Presence"
    }

    async fn start(&self, cancellation_token: CancellationToken) -> anyhow::Result<()> {
        tracing::info!(
            service = self.name(),
            timeout_secs = self.timeout.as_secs(),
            cleanup_interval_secs = self.cleanup_interval.as_secs(),
            "Service started"
        );

        let mut interval = tokio::time::interval(self.cleanup_interval);

        loop {
            tokio::select! {
                _ = cancellation_token.cancelled() => {
                    tracing::info!(service = self.name(), "Received shutdown signal");
                    break;
                }
                _ = interval.tick() => {
                    let removed = self.cleanup_stale();
                    if removed > 0 {
                        tracing::debug!(
                            service = self.name(),
                            removed_count = removed,
                            active_count = self.users.len(),
                            "Cleaned up stale presence"
                        );
                    }
                }
            }
        }

        tracing::info!(service = self.name(), "Service stopped");
        Ok(())
    }

    fn is_healthy(&self) -> bool {
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
