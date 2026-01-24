use async_trait::async_trait;
use std::any::Any;
use tokio_util::sync::CancellationToken;

/// Service trait for defining service lifecycle
///
/// Q: Why use a trait for services?
/// A: Enables uniform lifecycle management:
///    - All services start/stop the same way
///    - ServiceMonitor can manage any service
///    - Easy to add new services without changing orchestration code
///
/// Q: Why async_trait?
/// A: Rust doesn't natively support async fn in traits yet.
///    async_trait macro provides this capability with minimal overhead.
///
/// Pattern used in: Madara, Reth, Lighthouse, and many production systems
#[async_trait]
pub trait Service: Send + Sync + 'static {
    /// Human-readable name for logging
    fn name(&self) -> &'static str;

    /// Start the service
    ///
    /// Q: Why pass CancellationToken?
    /// A: Services need to know when to stop. CancellationToken provides:
    ///    - Cooperative cancellation (no forced kill)
    ///    - Can be cloned and shared across tasks
    ///    - Child tokens for hierarchical cancellation
    ///
    /// Implementation should:
    /// 1. Spawn background tasks
    /// 2. Return quickly (don't block)
    /// 3. Monitor cancellation_token.cancelled() in loops
    async fn start(&self, cancellation_token: CancellationToken) -> anyhow::Result<()>;

    /// Check if service is healthy
    ///
    /// Q: Why health checks?
    /// A: Enables:
    ///    - Kubernetes readiness/liveness probes
    ///    - Load balancer health checks
    ///    - Monitoring and alerting
    ///    - Automatic restart of unhealthy services
    fn is_healthy(&self) -> bool {
        true // Default: always healthy
    }

    /// Downcast to concrete type for type-specific operations
    ///
    /// Q: Why as_any()?
    /// A: Sometimes need access to service-specific methods.
    ///    This enables downcasting from dyn Service to concrete type.
    fn as_any(&self) -> &dyn Any;
}

/// Service status for monitoring
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceStatus {
    /// Service is starting up
    Starting,
    /// Service is running normally
    Running,
    /// Service is shutting down
    Stopping,
    /// Service has stopped
    Stopped,
    /// Service encountered an error
    Failed,
}

impl std::fmt::Display for ServiceStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ServiceStatus::Starting => write!(f, "Starting"),
            ServiceStatus::Running => write!(f, "Running"),
            ServiceStatus::Stopping => write!(f, "Stopping"),
            ServiceStatus::Stopped => write!(f, "Stopped"),
            ServiceStatus::Failed => write!(f, "Failed"),
        }
    }
}
