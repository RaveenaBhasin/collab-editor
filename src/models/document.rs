use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::operation::{Operation, OperationType};

/// A collaborative document with thread-safe content
///
/// Q: Why RwLock instead of Mutex?
/// A: RwLock allows multiple concurrent readers OR one writer.
///    Mutex allows only one accessor at a time.
///    For documents: many clients read, few write simultaneously.
///
/// Q: Why parking_lot::RwLock instead of std::sync::RwLock?
/// A: parking_lot is faster (no syscall for uncontended locks),
///    doesn't poison on panic, and has try_lock with timeout.
pub struct Document {
    pub id: Uuid,
    pub title: String,
    /// Content protected by RwLock for concurrent access
    content: RwLock<String>,
    /// Version counter for conflict detection
    version: RwLock<u64>,
}

/// Serializable document snapshot (for sending to clients)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentSnapshot {
    pub id: Uuid,
    pub title: String,
    pub content: String,
    pub version: u64,
}

impl Document {
    /// Create a new empty document
    pub fn new(title: String) -> Self {
        Self {
            id: Uuid::new_v4(),
            title,
            content: RwLock::new(String::new()),
            version: RwLock::new(0),
        }
    }

    /// Create document with existing ID (for loading from storage)
    pub fn with_id(id: Uuid, title: String, content: String, version: u64) -> Self {
        Self {
            id,
            title,
            content: RwLock::new(content),
            version: RwLock::new(version),
        }
    }

    /// Get current content (read lock)
    ///
    /// Q: What happens if someone holds a write lock?
    /// A: This blocks until write lock is released.
    ///    RwLock is fair - readers don't starve writers.
    pub fn content(&self) -> String {
        self.content.read().clone()
    }

    /// Get current version
    pub fn version(&self) -> u64 {
        *self.version.read()
    }

    /// Get a snapshot of the document
    pub fn snapshot(&self) -> DocumentSnapshot {
        DocumentSnapshot {
            id: self.id,
            title: self.title.clone(),
            content: self.content(),
            version: self.version(),
        }
    }

    /// Apply an operation to the document
    ///
    /// Q: Why return Result instead of panicking?
    /// A: Operations from clients may be invalid (out of bounds).
    ///    We should handle gracefully, not crash the server.
    pub fn apply_operation(&self, operation: &Operation) -> Result<u64, DocumentError> {
        // Acquire write lock for content modification
        let mut content = self.content.write();
        let mut version = self.version.write();

        match &operation.op_type {
            OperationType::Insert { position, text } => {
                // Validate position
                if *position > content.len() {
                    return Err(DocumentError::InvalidPosition {
                        position: *position,
                        length: content.len(),
                    });
                }
                content.insert_str(*position, text);
            }
            OperationType::Delete { position, length } => {
                // Validate range
                if *position + *length > content.len() {
                    return Err(DocumentError::InvalidRange {
                        position: *position,
                        length: *length,
                        content_length: content.len(),
                    });
                }
                content.drain(*position..*position + *length);
            }
        }

        // Increment version
        *version += 1;
        Ok(*version)
    }
}

/// Document operation errors
#[derive(Debug, thiserror::Error)]
pub enum DocumentError {
    #[error("Invalid position {position} for content length {length}")]
    InvalidPosition { position: usize, length: usize },

    #[error("Invalid range: position {position} + length {length} exceeds content length {content_length}")]
    InvalidRange {
        position: usize,
        length: usize,
        content_length: usize,
    },
}
