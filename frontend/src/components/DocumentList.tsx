import { useState } from 'react';
import type { DocumentSnapshot } from '../types';
import { createDocument } from '../api';
import './DocumentList.css';

interface DocumentListProps {
  documents: DocumentSnapshot[];
  selectedId: string | null;
  onSelect: (id: string) => void;
  onRefresh: () => void;
}

export function DocumentList({ documents, selectedId, onSelect, onRefresh }: DocumentListProps) {
  const [newTitle, setNewTitle] = useState('');
  const [creating, setCreating] = useState(false);

  const handleCreate = async () => {
    if (!newTitle.trim()) return;

    setCreating(true);
    try {
      await createDocument(newTitle.trim());
      setNewTitle('');
      onRefresh();
    } catch (e) {
      console.error('Failed to create document:', e);
    } finally {
      setCreating(false);
    }
  };

  return (
    <div className="document-list">
      <h2>Documents</h2>

      <div className="new-document">
        <input
          type="text"
          placeholder="New document title"
          value={newTitle}
          onChange={(e) => setNewTitle(e.target.value)}
          onKeyDown={(e) => e.key === 'Enter' && handleCreate()}
        />
        <button onClick={handleCreate} disabled={creating || !newTitle.trim()}>
          {creating ? '...' : '+'}
        </button>
      </div>

      <ul className="document-items">
        {documents.map((doc) => (
          <li
            key={doc.id}
            className={doc.id === selectedId ? 'selected' : ''}
            onClick={() => onSelect(doc.id)}
          >
            <span className="doc-title">{doc.title}</span>
            <span className="doc-version">v{doc.version}</span>
          </li>
        ))}
      </ul>

      <button className="refresh-btn" onClick={onRefresh}>
        Refresh
      </button>
    </div>
  );
}
