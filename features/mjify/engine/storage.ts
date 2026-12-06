/**
 * This device's MJify data: user presets in IndexedDB and two small flags in localStorage. Nothing here throws:
 * unavailable storage reads as empty and writes resolve false.
 */
import { HAS_MJIFIED_KEY, IDB_STORE, IDLE_PREF_KEY, SIDE_MAX, SIDE_MIN } from './constants';
import { decodeAssignments, encodeAssignments, isPermutation } from './image';
import { readString, writeString } from '@/lib/core/persist';
import type { Preset } from './types';

interface StoredPreset {
  id: string;
  name: string;
  side: number;
  source: Uint8Array;
  /** encodeAssignments: little-endian u16. */
  assignments: Uint8Array;
  createdAt: number;
}

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    // The name is a literal on purpose: the device-data registry test finds databases by this call's text.
    const req = indexedDB.open('mjify', 1);
    req.onupgradeneeded = () => req.result.createObjectStore(IDB_STORE, { keyPath: 'id' });
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
    req.onblocked = () => reject(new Error('mjify database blocked'));
  });
}

function done(tx: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
    tx.onabort = () => reject(tx.error);
  });
}

/** A record read back is checked before it becomes a Preset: a damaged one is skipped, not thrown. */
function toPreset(raw: unknown): Preset | null {
  if (typeof raw !== 'object' || raw === null) return null;
  const r = raw as Partial<StoredPreset>;
  const { id, name, side, source, assignments } = r;
  if (typeof id !== 'string' || typeof name !== 'string' || typeof side !== 'number') return null;
  if (!Number.isInteger(side) || side < SIDE_MIN || side > SIDE_MAX) return null;
  if (!(source instanceof Uint8Array) || source.length !== side * side * 3) return null;
  if (!(assignments instanceof Uint8Array) || assignments.length !== side * side * 2) return null;
  const decoded = decodeAssignments(assignments);
  if (!isPermutation(decoded)) return null;
  return { id, name, side, source, assignments: decoded, builtin: false };
}

let lastCreatedAt = 0;

/** Oldest first. */
export async function listUserPresets(): Promise<Preset[]> {
  try {
    const db = await openDb();
    try {
      const rows = await new Promise<unknown[]>((resolve, reject) => {
        const req = db.transaction(IDB_STORE).objectStore(IDB_STORE).getAll();
        req.onsuccess = () => resolve(req.result);
        req.onerror = () => reject(req.error);
      });
      return rows
        .map((row, order) => ({ order, at: (row as Partial<StoredPreset>).createdAt ?? 0, preset: toPreset(row) }))
        .filter((r): r is { order: number; at: number; preset: Preset } => r.preset !== null)
        .sort((a, b) => a.at - b.at || a.order - b.order)
        .map((r) => r.preset);
    } finally {
      db.close();
    }
  } catch {
    return [];
  }
}

export async function saveUserPreset(preset: Preset): Promise<boolean> {
  try {
    const db = await openDb();
    try {
      // Strictly increasing, so two presets saved in the same millisecond keep their order.
      lastCreatedAt = Math.max(Date.now(), lastCreatedAt + 1);
      const record: StoredPreset = {
        id: preset.id,
        name: preset.name,
        side: preset.side,
        source: preset.source,
        assignments: encodeAssignments(preset.assignments),
        createdAt: lastCreatedAt,
      };
      const tx = db.transaction(IDB_STORE, 'readwrite');
      tx.objectStore(IDB_STORE).put(record);
      await done(tx);
      return true;
    } finally {
      db.close();
    }
  } catch {
    return false;
  }
}

export async function deleteUserPreset(id: string): Promise<boolean> {
  try {
    const db = await openDb();
    try {
      const tx = db.transaction(IDB_STORE, 'readwrite');
      tx.objectStore(IDB_STORE).delete(id);
      await done(tx);
      return true;
    } finally {
      db.close();
    }
  } catch {
    return false;
  }
}

export function hasMjifiedOnce(): boolean {
  return readString(HAS_MJIFIED_KEY) === '1';
}

export function markMjifiedOnce(): void {
  writeString(HAS_MJIFIED_KEY, '1');
}

export function readIdlePref(): 'on' | 'off' | null {
  const value = readString(IDLE_PREF_KEY);
  return value === 'on' || value === 'off' ? value : null;
}

export function writeIdlePref(value: 'on' | 'off'): void {
  writeString(IDLE_PREF_KEY, value);
}
