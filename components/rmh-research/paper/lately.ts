/**
 * The sheets held lately: up to six, newest first, kept in this browser only. They hang on the way back, the row under
 * the eye, in the cells the place's own parents leave free (silo/silo-data.ts `backEntries`; silo/Room.tsx writes one
 * when a leaf reaches `held`), and are listed in every sheet's foot. Only leaves are kept: a place is derived from its
 * address and is never "held". Nothing is sent anywhere and nothing is counted; a private window simply has none.
 *
 * One versioned list under `rr-lately` through `lib/core/persist.ts`; the device registry names the key, so the device
 * page lists it and "Clear personal data" removes it. Client-safe: no React but the one hook.
 */
import { useSyncExternalStore } from 'react';
import { persisted, readString } from '@/lib/core/persist';

export const LATELY_KEY = 'rr-lately';
export const LATELY_MAX = 6;
const CHANGED = 'rr-lately-changed';

/** A sheet as the wall draws it: its address, kind, title and meta line. */
export interface LatelyEntry {
  href: string;
  kind: string;
  title: string;
  meta: string;
}

const HOME = '/rmh-research';

/** Addresses never kept: the lobby, a result list (it is asked again, and spends an allowance) and the redirects. */
export function isLatelyHref(href: string): boolean {
  if (!href.startsWith(`${HOME}/`) || href.length > 300) return false;
  const path = href.split(/[?#]/)[0];
  return path !== `${HOME}/search` && path !== `${HOME}/archive` && path !== `${HOME}/credits`;
}

const clip = (v: unknown, max: number): string | null => (typeof v === 'string' ? v.slice(0, max) : null);

function asEntry(v: unknown): LatelyEntry | null {
  if (typeof v !== 'object' || v === null || Array.isArray(v)) return null;
  const o = v as Record<string, unknown>;
  const href = clip(o.href, 300);
  const kind = clip(o.kind, 60);
  const title = clip(o.title, 240);
  const meta = clip(o.meta, 240);
  if (href === null || kind === null || title === null || meta === null || !isLatelyHref(href) || !title.trim()) return null;
  return { href, kind, title, meta };
}

/** A stored list as the page may use it: shape-checked, repeats dropped, at most six. */
export function validLately(v: unknown): LatelyEntry[] | undefined {
  if (!Array.isArray(v)) return undefined;
  const seen = new Set<string>();
  const out: LatelyEntry[] = [];
  for (const item of v) {
    const e = asEntry(item);
    if (!e || seen.has(e.href)) continue;
    seen.add(e.href);
    out.push(e);
    if (out.length >= LATELY_MAX) break;
  }
  return out;
}

const store = persisted<LatelyEntry[]>({ key: LATELY_KEY, version: 1, fallback: [], validate: validLately });

/** `list` with `entry` first: a sheet held again moves to the front instead of appearing twice. Pure. */
export function withLately(list: readonly LatelyEntry[], entry: LatelyEntry): LatelyEntry[] {
  const e = asEntry(entry);
  if (!e) return [...list].slice(0, LATELY_MAX);
  return [e, ...list.filter((x) => x.href !== e.href)].slice(0, LATELY_MAX);
}

export function readLately(): LatelyEntry[] {
  return store.read();
}

/** Keep a sheet that has just been held. Returns the new list. A result list or a status page is not kept. */
export function pushLately(entry: LatelyEntry): LatelyEntry[] {
  const next = withLately(readLately(), entry);
  if (store.write(next) && typeof window !== 'undefined') window.dispatchEvent(new Event(CHANGED));
  return next;
}

// ── the hook ─────────────────────────────────────────────────────────────

const NONE: readonly LatelyEntry[] = [];
let cache: { raw: string | null; list: readonly LatelyEntry[] } = { raw: null, list: NONE };

function snapshot(): readonly LatelyEntry[] {
  const raw = readString(LATELY_KEY);
  if (raw !== cache.raw) cache = { raw, list: raw === null ? NONE : readLately() };
  return cache.list;
}

function subscribe(onChange: () => void): () => void {
  window.addEventListener(CHANGED, onChange);
  window.addEventListener('storage', onChange);
  return () => {
    window.removeEventListener(CHANGED, onChange);
    window.removeEventListener('storage', onChange);
  };
}

/** The sheets held lately, newest first. Empty on the server and on the first client render, then read. */
export function useLately(): readonly LatelyEntry[] {
  return useSyncExternalStore(subscribe, snapshot, () => NONE);
}
