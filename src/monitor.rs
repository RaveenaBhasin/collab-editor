use std::sync::Arc;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::services::Service;

/// Manages service lifecycle
///
/// Q: Why a ServiceMonitor?
/// A: Centralized service management:
///    - Start all services uniformly
///    - Graceful shutdown coordination
///    - Health check aggregation
///    - Error propagation
///
/// Pattern used in: Madara, Reth, Lighthouse blockchain clients
pub struct ServiceMonitor {
    /// Running services with their join handles
    services: Vec<(Arc<dyn Service>, JoinHandle<anyhow::Result<()>>)>,
    /// Root cancellation token - cancelling this stops all services
    cancellation_token: CancellationToken,
}

impl ServiceMonitor {
    pub fn new() -> Self {
        Self {
            services: Vec::new(),
            cancellation_token: CancellationToken::new(),
        }
    }

    /// Get a child cancellation token for services
    ///
    /// Q: Why child tokens?
    /// A: Hierarchical cancellation:
    ///    - Cancelling parent cancels all children
    ///    - Children can be cancelled independently
    ///    - Useful for service-specific shutdown
    pub fn cancellation_token(&self) -> CancellationToken {
        self.cancellation_token.clone()
    }

    /// Register and start a service
    ///
    /// Q: Why Arc<dyn Service>?
    /// A: Need to:
    ///    - Store reference for health checks
    ///    - Share with spawned task
    ///    - Support multiple service types
    pub async fn start_service(&mut self, service: Arc<dyn Service>) -> anyhow::Result<()> {
        let name = service.name();
        let token = self.cancellation_token.clone();
        let service_clone = service.clone();

        tracing::info!(service = name, "Starting service");

        // Spawn service on its own task
        // Q: Why spawn instead of just calling start()?
        // A: Services run concurrently. If we awaited each start(),
        //    they would run sequentially and blocking services
        //    (like HTTP server) would prevent others from starting.
        let handle = tokio::spawn(async move {
            service_clone.start(token).await
        });

        self.services.push((service, handle));
        Ok(())
    }

    /// Check if all services are healthy
    pub fn is_healthy(&self) -> bool {
        self.services.iter().all(|(service, _)| service.is_healthy())
    }

    /// Get status of all services
    pub fn status(&self) -> Vec<(&'static str, bool)> {
        self.services
            .iter()
            .map(|(service, _)| (service.name(), service.is_healthy()))
            .collect()
    }

    /// Initiate graceful shutdown
    ///
    /// Q: How does graceful shutdown work?
    /// A: 1. Cancel the root token (signals all services to stop)
    ///    2. Services see cancellation in their select! loops
    ///    3. Services perform cleanup and return from start()
    ///    4. JoinHandles complete
    ///    5. We wait for all handles (with timeout)
    pub async fn shutdown(&mut self) {
        tracing::info!("Initiating graceful shutdown");

        // Signal all services to stop
        self.cancellation_token.cancel();

        // Wait for all services to complete
        for (service, handle) in self.services.drain(..) {
            let name = service.name();
            tracing::debug!(service = name, "Waiting for service to stop");

            match tokio::time::timeout(
                std::time::Duration::from_secs(30),
                handle,
            ).await {
                Ok(Ok(Ok(()))) => {
                    tracing::info!(service = name, "Service stopped cleanly");
                }
                Ok(Ok(Err(e))) => {
                    tracing::error!(service = name, error = %e, "Service stopped with error");
                }
                Ok(Err(e)) => {
                    tracing::error!(service = name, error = %e, "Service task panicked");
                }
                Err(_) => {
                    tracing::warn!(service = name, "Service shutdown timed out");
                }
            }
        }

        tracing::info!("All services stopped");
    }
}

impl Default for ServiceMonitor {
    fn default() -> Self {
        Self::new()
    }
}
