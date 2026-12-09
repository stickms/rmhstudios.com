import { readString, writeString } from '@/lib/core/persist';

/**
 * What this device last saw on `/daily`'s Connections tab: whether there was a daily grid, and how many rows each list
 * had. While the lists load, the skeleton draws that shape and nothing more (`rmh-connections-shape`, written each time
 * the lists land; lib/device-data/registry.ts lists the key). On a first visit, or where the lists were last empty, it
 * reserves nothing and the lists arrive with their own fade: a tall skeleton of today's grid and two lists that gave
 * way to the one-line "No grids yet" collapsed the panel from 716 to 231px and pulled the page up about 485px as the
 * tab opened. The same trade as the library's Continue reading row (components/library/ContinueReading.tsx).
 */
export const CONNECTIONS_SHAPE_KEY = 'rmh-connections-shape';
/** Rows a list draws at most in the skeleton: past a screenful, more placeholders hold nothing the eye can see. */
export const SHAPE_MAX_ROWS = 10;

export interface ListsShape {
  daily: boolean;
  top: number;
  recent: number;
}

/** The skeleton's shape from what was stored, or `null` (reserve nothing) when nothing usable, or nothing at all, was. */
export function parseListsShape(raw: string | null): ListsShape | null {
  if (!raw) return null;
  const m = /^([01]):(\d{1,2}):(\d{1,2})$/.exec(raw);
  if (!m) return null;
  const shape = {
    daily: m[1] === '1',
    top: Math.min(Number(m[2]), SHAPE_MAX_ROWS),
    recent: Math.min(Number(m[3]), SHAPE_MAX_ROWS),
  };
  return shape.daily || shape.top || shape.recent ? shape : null;
}

/** The stored form of what the lists held when they landed. */
export function formatListsShape(data: { daily: unknown; top: readonly unknown[]; recent: readonly unknown[] }): string {
  const rows = (n: number) => Math.min(n, SHAPE_MAX_ROWS);
  return `${data.daily ? 1 : 0}:${rows(data.top.length)}:${rows(data.recent.length)}`;
}

export function readListsShape(): string | null {
  return readString(CONNECTIONS_SHAPE_KEY);
}

export function rememberListsShape(value: string) {
  // Storage blocked: the write fails quietly and the tab reserves nothing while it loads.
  if (readString(CONNECTIONS_SHAPE_KEY) !== value) writeString(CONNECTIONS_SHAPE_KEY, value);
}
