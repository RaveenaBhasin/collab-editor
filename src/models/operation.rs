use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Represents a text editing operation
///
/// Q: Why define operations as data instead of functions?
/// A: Operations as data can be:
///    - Serialized and sent over network
///    - Stored in database for undo/redo
///    - Transformed for conflict resolution (OT)
///    - Replayed for state reconstruction
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Operation {
    /// Unique operation ID for deduplication
    pub id: Uuid,
    /// Document this operation applies to
    pub document_id: Uuid,
    /// The actual operation type
    pub op_type: OperationType,
    /// Client that created this operation
    pub client_id: Uuid,
    /// Version number for ordering
    pub version: u64,
}

/// Types of text operations
///
/// Q: Why separate Insert and Delete instead of a single "Replace"?
/// A: Atomic operations are easier to transform in OT/CRDT algorithms.
///    Replace = Delete + Insert, which can be composed.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum OperationType {
    /// Insert text at position
    Insert {
        position: usize,
        text: String,
    },
    /// Delete text from position with length
    Delete {
        position: usize,
        length: usize,
    },
}

impl Operation {
    /// Create a new insert operation
    pub fn insert(document_id: Uuid, client_id: Uuid, position: usize, text: String, version: u64) -> Self {
        Self {
            id: Uuid::new_v4(),
            document_id,
            op_type: OperationType::Insert { position, text },
            client_id,
            version,
        }
    }

    /// Create a new delete operation
    pub fn delete(document_id: Uuid, client_id: Uuid, position: usize, length: usize, version: u64) -> Self {
        Self {
            id: Uuid::new_v4(),
            document_id,
            op_type: OperationType::Delete { position, length },
            client_id,
            version,
        }
    }
}
