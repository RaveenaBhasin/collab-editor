import { useEffect, useRef, useState } from 'react';
import { useWebSocket } from '../hooks/useWebSocket';
import { ConnectionStatus } from './ConnectionStatus';
import './Editor.css';

interface EditorProps {
  documentId: string;
}

export function Editor({ documentId }: EditorProps) {
  const [content, setContent] = useState('');
  const [version, setVersion] = useState(0);
  const { send, lastMessage, status, clientId } = useWebSocket(documentId);
  const textareaRef = useRef<HTMLTextAreaElement>(null);

  // Handle incoming messages
  useEffect(() => {
    if (!lastMessage) return;

    if (lastMessage.type === 'Sync') {
      setContent(lastMessage.content);
      setVersion(lastMessage.version);
    } else if (lastMessage.type === 'Operation' && lastMessage.op) {
      const op = lastMessage.op;

      // Ignore operations from ourselves (we already applied locally)
      if (clientId && op.client_id === clientId) {
        return;
      }

      if (op.Insert) {
        setContent((prev) => {
          const { position, text } = op.Insert!;
          return prev.slice(0, position) + text + prev.slice(position);
        });
      } else if (op.Delete) {
        setContent((prev) => {
          const { position, length } = op.Delete!;
          return prev.slice(0, position) + prev.slice(position + length);
        });
      }
    } else if (lastMessage.type === 'Error') {
      console.error('Server error:', lastMessage.message);
    }
  }, [lastMessage, clientId]);

  // Handle local changes
  const handleChange = (e: React.ChangeEvent<HTMLTextAreaElement>) => {
    const newContent = e.target.value;
    const oldContent = content;

    // Simple diff: find the change
    if (newContent.length > oldContent.length) {
      // Insertion
      const diff = newContent.length - oldContent.length;
      const position = findChangePosition(oldContent, newContent);
      const text = newContent.slice(position, position + diff);

      send({ type: 'Insert', position, text });
    } else if (newContent.length < oldContent.length) {
      // Deletion
      const diff = oldContent.length - newContent.length;
      const position = findChangePosition(newContent, oldContent);

      send({ type: 'Delete', position, length: diff });
    }

    setContent(newContent);
  };

  return (
    <div className="editor">
      <div className="editor-header">
        <span className="version">Version: {version}</span>
        <ConnectionStatus status={status} />
      </div>
      <textarea
        ref={textareaRef}
        className="editor-textarea"
        value={content}
        onChange={handleChange}
        placeholder="Start typing..."
        disabled={status !== 'connected'}
      />
    </div>
  );
}

// Find the position where two strings start to differ
function findChangePosition(shorter: string, longer: string): number {
  const minLen = Math.min(shorter.length, longer.length);
  for (let i = 0; i < minLen; i++) {
    if (shorter[i] !== longer[i]) {
      return i;
    }
  }
  return minLen;
}
