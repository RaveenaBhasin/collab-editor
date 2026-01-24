use dashmap::DashMap;
use std::sync::Arc;
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::models::{Document, DocumentSnapshot, Operation};

/// Thread-safe document storage using DashMap
///
/// Q: Why DashMap instead of HashMap with RwLock?
/// A: DashMap shards internally - multiple threads can access
///    different documents without blocking each other.
///    HashMap<K,V> with RwLock blocks ALL access during any write.
///
/// Q: What's the performance difference?
/// A: For N threads accessing different keys:
///    - RwLock<HashMap>: Serialized access, O(N) contention
///    - DashMap: Parallel access, O(1) contention per shard
///
/// Real-world impact: 10x+ throughput for concurrent document access
pub struct DocumentStore {
    /// Documents indexed by ID
    /// Q: Why Arc<Document> instead of Document?
    /// A: We need to share document references with handlers
    ///    without cloning the entire document content.
    documents: DashMap<Uuid, Arc<Document>>,

    /// Broadcast channels per document for real-time updates
    /// Q: Why separate broadcast per document?
    /// A: Clients only care about their document's changes.
    ///    Global broadcast would send irrelevant updates.
    broadcasters: DashMap<Uuid, broadcast::Sender<Operation>>,
}

impl DocumentStore {
    /// Create a new empty document store
    pub fn new() -> Self {
        Self {
            documents: DashMap::new(),
            broadcasters: DashMap::new(),
        }
    }

    /// Create a new document and return its ID
    pub fn create_document(&self, title: String) -> Uuid {
        let doc = Document::new(title);
        let id = doc.id;

        // Create broadcast channel for this document
        let (tx, _rx) = broadcast::channel(100);

        self.documents.insert(id, Arc::new(doc));
        self.broadcasters.insert(id, tx);

        tracing::info!("Created document: {}", id);
        id
    }

    /// Get a document by ID
    ///
    /// Q: Why return Arc<Document> instead of &Document?
    /// A: DashMap guards are short-lived. Arc lets us hold
    ///    the document reference after the guard is dropped.
    pub fn get_document(&self, id: &Uuid) -> Option<Arc<Document>> {
        self.documents.get(id).map(|doc| Arc::clone(&doc))
    }

    /// Get snapshot of a document
    pub fn get_snapshot(&self, id: &Uuid) -> Option<DocumentSnapshot> {
        self.get_document(id).map(|doc| doc.snapshot())
    }

    /// List all documents (returns snapshots)
    pub fn list_documents(&self) -> Vec<DocumentSnapshot> {
        self.documents
            .iter()
            .map(|entry| entry.value().snapshot())
            .collect()
    }

    /// Subscribe to document changes
    pub fn subscribe(&self, document_id: &Uuid) -> Option<broadcast::Receiver<Operation>> {
        self.broadcasters
            .get(document_id)
            .map(|tx| tx.subscribe())
    }

    /// Apply operation and broadcast to subscribers
    pub fn apply_and_broadcast(
        &self,
        operation: Operation,
    ) -> Result<u64, crate::models::document::DocumentError> {
        let doc = self
            .get_document(&operation.document_id)
            .ok_or_else(|| crate::models::document::DocumentError::InvalidPosition {
                position: 0,
                length: 0,
            })?;

        // Apply operation to document
        let new_version = doc.apply_operation(&operation)?;

        // Broadcast to subscribers
        if let Some(tx) = self.broadcasters.get(&operation.document_id) {
            let _ = tx.send(operation); // Ignore if no subscribers
        }

        Ok(new_version)
    }

    /// Delete a document
    pub fn delete_document(&self, id: &Uuid) -> bool {
        let removed = self.documents.remove(id).is_some();
        self.broadcasters.remove(id);
        if removed {
            tracing::info!("Deleted document: {}", id);
        }
        removed
    }

    /// Get document count
    pub fn count(&self) -> usize {
        self.documents.len()
    }
}

impl Default for DocumentStore {
    fn default() -> Self {
        Self::new()
    }
}
