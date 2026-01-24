import { useCallback, useEffect, useRef, useState } from 'react';
import type { ClientMessage, ConnectionStatus, ServerMessage } from '../types';

const WS_BASE = 'ws://127.0.0.1:8080';

interface UseWebSocketReturn {
  send: (message: ClientMessage) => void;
  lastMessage: ServerMessage | null;
  status: ConnectionStatus;
  clientId: string | null;
}

export function useWebSocket(documentId: string | null): UseWebSocketReturn {
  const [status, setStatus] = useState<ConnectionStatus>('disconnected');
  const [lastMessage, setLastMessage] = useState<ServerMessage | null>(null);
  const [clientId, setClientId] = useState<string | null>(null);
  const wsRef = useRef<WebSocket | null>(null);

  useEffect(() => {
    if (!documentId) {
      return;
    }

    setStatus('connecting');
    setClientId(null);
    const ws = new WebSocket(`${WS_BASE}/documents/${documentId}/ws`);
    wsRef.current = ws;

    ws.onopen = () => {
      setStatus('connected');
    };

    ws.onmessage = (event) => {
      try {
        const message = JSON.parse(event.data) as ServerMessage;
        // Store client ID when we receive it from server
        if (message.type === 'Connected') {
          setClientId(message.client_id);
        } else {
          setLastMessage(message);
        }
      } catch (e) {
        console.error('Failed to parse message:', e);
      }
    };

    ws.onclose = () => {
      setStatus('disconnected');
    };

    ws.onerror = (error) => {
      console.error('WebSocket error:', error);
      setStatus('disconnected');
    };

    return () => {
      ws.close();
      wsRef.current = null;
    };
  }, [documentId]);

  const send = useCallback((message: ClientMessage) => {
    if (wsRef.current?.readyState === WebSocket.OPEN) {
      wsRef.current.send(JSON.stringify(message));
    }
  }, []);

  return { send, lastMessage, status, clientId };
}
