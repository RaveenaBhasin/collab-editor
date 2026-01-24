// Document types matching backend
export interface DocumentSnapshot {
  id: string;
  title: string;
  content: string;
  version: number;
}

// WebSocket message types (match backend)
export type ClientMessage =
  | { type: 'Insert'; position: number; text: string }
  | { type: 'Delete'; position: number; length: number }
  | { type: 'Sync' };

export type ServerMessage =
  | { type: 'Connected'; client_id: string }
  | { type: 'Sync'; content: string; version: number }
  | { type: 'Operation'; op: Operation }
  | { type: 'Error'; message: string };

export interface Operation {
  client_id: string;
  Insert?: { position: number; text: string };
  Delete?: { position: number; length: number };
}

export type ConnectionStatus = 'connecting' | 'connected' | 'disconnected';
