import { useEffect, useState } from 'react';
import { DocumentList } from './components/DocumentList';
import { Editor } from './components/Editor';
import { listDocuments } from './api';
import type { DocumentSnapshot } from './types';
import './App.css';

function App() {
  const [documents, setDocuments] = useState<DocumentSnapshot[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const fetchDocuments = async () => {
    try {
      setError(null);
      const docs = await listDocuments();
      setDocuments(docs);
    } catch (e) {
      setError('Failed to load documents. Is the backend running?');
      console.error(e);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    fetchDocuments();
  }, []);

  return (
    <div className="app">
      <aside className="sidebar">
        <h1 className="app-title">Collab Editor</h1>
        {loading ? (
          <p className="loading">Loading...</p>
        ) : error ? (
          <p className="error">{error}</p>
        ) : (
          <DocumentList
            documents={documents}
            selectedId={selectedId}
            onSelect={setSelectedId}
            onRefresh={fetchDocuments}
          />
        )}
      </aside>
      <main className="editor-area">
        {selectedId ? (
          <Editor documentId={selectedId} />
        ) : (
          <div className="placeholder">
            <p>Select a document to edit</p>
          </div>
        )}
      </main>
    </div>
  );
}

export default App;
