import type { DocumentSnapshot } from './types';

const API_BASE = 'http://127.0.0.1:8080';

export async function listDocuments(): Promise<DocumentSnapshot[]> {
  const res = await fetch(`${API_BASE}/documents`);
  if (!res.ok) {
    throw new Error(`Failed to list documents: ${res.status}`);
  }
  return res.json();
}

export async function createDocument(title: string): Promise<{ id: string }> {
  const res = await fetch(`${API_BASE}/documents`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ title }),
  });
  if (!res.ok) {
    throw new Error(`Failed to create document: ${res.status}`);
  }
  return res.json();
}

export async function getDocument(id: string): Promise<DocumentSnapshot> {
  const res = await fetch(`${API_BASE}/documents/${id}`);
  if (!res.ok) {
    throw new Error(`Failed to get document: ${res.status}`);
  }
  return res.json();
}

export async function deleteDocument(id: string): Promise<void> {
  const res = await fetch(`${API_BASE}/documents/${id}`, {
    method: 'DELETE',
  });
  if (!res.ok && res.status !== 204) {
    throw new Error(`Failed to delete document: ${res.status}`);
  }
}
