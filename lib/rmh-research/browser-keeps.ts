/**
 * Papers kept in this browser, with no account (FINAL.md section 8.9, owner 2026-12-14: "keep papers in this browser
 * without an account, merged on sign-in").
 *
 * One versioned list under `rr-kept` through `lib/core/persist.ts` (never raw Web Storage; the device registry names
 * the key, so the device page lists it and "Clear personal data" removes it). Each keep holds the paper's address,
 * the citation snapshot taken when it was kept (`toCiteRecord`), so it cites and exports with no request, and the
 * reader's own shelf: status, note, tags, the page reached and when it was kept. The list is capped at `KEPT_MAX`.
 *
 * On sign-in, `mergeKeeps` saves each keep into the account through the library's own save call (an upsert on the
 * member and paper, so a paper already in the library is never doubled), carries the shelf over, and only then drops
 * that keep from this browser. A keep whose save fails stays here for the next try. Client-safe: no React, no I/O
 * beyond Web Storage.
 */
import { persisted } from '@/lib/core/persist';
import { CITE_MAX_AUTHORS, type CiteRecord } from './cite-record';
import { LIBRARY_LIMITS, READ_STATUSES, type ReadStatus, type SavedWorkView } from './library.contract';

/** The Web Storage key (`lib/device-data/registry.ts`, store `research-kept`). */
export const KEPT_KEY = 'rr-kept';
export const KEPT_VERSION = 1;
/** Papers one browser may keep. A browser is not a library: past this, sign in. */
export const KEPT_MAX = 200;

export interface BrowserKeep {
  /** The site's paper address (`W…` or `pmid:…`), as `CiteRecord.id`. */
  id: string;
  rec: CiteRecord;
  status: ReadStatus;
  note: string;
  tags: string[];
  /** The page reached in the reader, 1-based. */
  page: number | null;
  /** When it was kept, ISO. */
  addedAt: string;
}

export type KeepPatch = Partial<Pick<BrowserKeep, 'status' | 'note' | 'tags' | 'page'>>;

// ── shape checks: what the list may hold, whatever an older build or another tab wrote ──

type Obj = Record<string, unknown>;
const isObj = (v: unknown): v is Obj => typeof v === 'object' && v !== null && !Array.isArray(v);
const str = (v: unknown): string | null => (typeof v === 'string' ? v : null);
const int = (v: unknown): number | null => (typeof v === 'number' && Number.isInteger(v) ? v : null);

/** One tag as the library stores it: Unicode-normalised, inner whitespace closed, 1 to 40 characters. */
export function tidyTag(raw: string): string {
  return raw.normalize('NFC').replace(/\s+/g, ' ').trim().slice(0, LIBRARY_LIMITS.tagLength);
}

/** Tags tidied, empty ones and repeats (ignoring case) dropped, at most the library's 20. */
export function tidyTags(tags: readonly string[]): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const raw of tags) {
    const tag = tidyTag(raw);
    const key = tag.toLowerCase();
    if (!tag || seen.has(key)) continue;
    seen.add(key);
    out.push(tag);
  }
  return out.slice(0, LIBRARY_LIMITS.tags);
}

function asRecord(v: unknown): CiteRecord | undefined {
  if (!isObj(v)) return undefined;
  const id = str(v.id);
  const title = str(v.title);
  if (!id || title === null || !Array.isArray(v.authors)) return undefined;
  const b = isObj(v.biblio) ? v.biblio : {};
  const ids = isObj(v.ids) ? v.ids : {};
  return {
    id,
    title,
    authors: v.authors.filter((a): a is string => typeof a === 'string').slice(0, CITE_MAX_AUTHORS),
    moreAuthors: v.moreAuthors === true,
    year: int(v.year),
    date: str(v.date),
    type: str(v.type),
    venue: str(v.venue),
    publisher: str(v.publisher),
    biblio: { volume: str(b.volume), issue: str(b.issue), firstPage: str(b.firstPage), lastPage: str(b.lastPage) },
    ids: { openalex: str(ids.openalex), doi: str(ids.doi), pmid: str(ids.pmid), pmcid: str(ids.pmcid), arxiv: str(ids.arxiv) },
    url: str(v.url),
  };
}

function asKeep(v: unknown): BrowserKeep | undefined {
  if (!isObj(v)) return undefined;
  const rec = asRecord(v.rec);
  const id = str(v.id);
  if (!rec || !id || rec.id !== id) return undefined;
  const status = READ_STATUSES.find((s) => s === v.status) ?? 'to_read';
  const page = int(v.page);
  return {
    id,
    rec,
    status,
    note: (str(v.note) ?? '').slice(0, LIBRARY_LIMITS.note),
    tags: Array.isArray(v.tags) ? tidyTags(v.tags.filter((t): t is string => typeof t === 'string')) : [],
    page: page !== null && page >= 1 && page <= LIBRARY_LIMITS.lastPage ? page : null,
    addedAt: str(v.addedAt) ?? new Date(0).toISOString(),
  };
}

/** The stored list, checked entry by entry: a bad entry is dropped, never the whole list. */
export function validateKeeps(v: unknown): BrowserKeep[] | undefined {
  if (!Array.isArray(v)) return undefined;
  const out: BrowserKeep[] = [];
  const seen = new Set<string>();
  for (const item of v) {
    const k = asKeep(item);
    if (!k || seen.has(k.id)) continue;
    seen.add(k.id);
    out.push(k);
    if (out.length >= KEPT_MAX) break;
  }
  return out;
}

const store = persisted<BrowserKeep[]>({ key: KEPT_KEY, version: KEPT_VERSION, fallback: [], validate: validateKeeps });

// ── the list, read once and shared, so every Keep button on a page agrees ──

const EMPTY: readonly BrowserKeep[] = Object.freeze([]);
let snapshot: readonly BrowserKeep[] | null = null;
const listeners = new Set<() => void>();

function emit(): void {
  for (const fn of listeners) fn();
}

/** The keeps, newest first as kept. A stable array until the list changes (for `useSyncExternalStore`). */
export function readKeeps(): readonly BrowserKeep[] {
  if (snapshot === null) snapshot = store.read();
  return snapshot;
}

/** What the server renders: nothing is kept on the server. */
export function serverKeeps(): readonly BrowserKeep[] {
  return EMPTY;
}

/** Listen for changes, from this tab or (through the `storage` event) another one. Returns the unsubscribe. */
export function subscribeKeeps(fn: () => void): () => void {
  listeners.add(fn);
  const onStorage = (e: StorageEvent) => {
    if (e.key !== null && e.key !== KEPT_KEY) return;
    snapshot = null;
    fn();
  };
  if (typeof window !== 'undefined') window.addEventListener('storage', onStorage);
  return () => {
    listeners.delete(fn);
    if (typeof window !== 'undefined') window.removeEventListener('storage', onStorage);
  };
}

function save(next: BrowserKeep[]): boolean {
  const ok = store.write(next);
  // Read back what is really stored, so a blocked or full storage never shows a keep that is not there.
  snapshot = ok ? next : store.read();
  emit();
  return ok;
}

export function findKeep(id: string): BrowserKeep | undefined {
  return readKeeps().find((k) => k.id === id);
}

export type KeepOutcome = { ok: true; keep: BrowserKeep } | { ok: false; reason: 'full' | 'blocked' };

/** Keep a paper in this browser. Keeping it again leaves its shelf as it was. */
export function keepInBrowser(rec: CiteRecord, now: Date = new Date()): KeepOutcome {
  const list = readKeeps();
  const had = list.find((k) => k.id === rec.id);
  if (had) return { ok: true, keep: had };
  if (list.length >= KEPT_MAX) return { ok: false, reason: 'full' };
  const keep: BrowserKeep = { id: rec.id, rec, status: 'to_read', note: '', tags: [], page: null, addedAt: now.toISOString() };
  return save([keep, ...list]) ? { ok: true, keep } : { ok: false, reason: 'blocked' };
}

/** Change a keep's shelf. Undefined when the paper is not kept here. */
export function updateKeep(id: string, patch: KeepPatch): BrowserKeep | undefined {
  const list = readKeeps();
  const at = list.findIndex((k) => k.id === id);
  if (at < 0) return undefined;
  const cur = list[at]!;
  const page = patch.page === undefined ? cur.page : patch.page;
  const next: BrowserKeep = {
    ...cur,
    ...(patch.status ? { status: patch.status } : {}),
    ...(patch.note !== undefined ? { note: patch.note.trim().slice(0, LIBRARY_LIMITS.note) } : {}),
    ...(patch.tags ? { tags: tidyTags(patch.tags) } : {}),
    page: page !== null && Number.isInteger(page) && page >= 1 && page <= LIBRARY_LIMITS.lastPage ? page : null,
  };
  const copy = list.slice();
  copy[at] = next;
  save(copy);
  return next;
}

/** Take a paper out of this browser's keeps. */
export function dropKeep(id: string): void {
  const list = readKeeps();
  if (!list.some((k) => k.id === id)) return;
  save(list.filter((k) => k.id !== id));
}

// ── merging into the account on sign-in ──

const RANK: Record<ReadStatus, number> = { to_read: 0, reading: 1, done: 2 };

/**
 * What to change on the account's copy so it holds the browser's shelf too, or null when it already does. Nothing the
 * member wrote in either place is lost: tags are joined, notes are joined (the account's first), the status is the
 * furthest along, and the page is the browser's when the account has none.
 */
export function mergePatch(account: SavedWorkView, keep: BrowserKeep): KeepPatch | null {
  const patch: KeepPatch = {};
  const tags = tidyTags([...account.tags, ...keep.tags]);
  if (tags.length !== account.tags.length || tags.some((t, i) => t !== account.tags[i])) patch.tags = tags;
  const mine = keep.note.trim();
  if (mine && !account.note.includes(mine)) {
    patch.note = (account.note.trim() ? `${account.note.trim()}\n\n${mine}` : mine).slice(0, LIBRARY_LIMITS.note);
  }
  if (RANK[keep.status] > RANK[account.status]) patch.status = keep.status;
  if (keep.page !== null && account.lastPage === null) patch.page = keep.page;
  return Object.keys(patch).length ? patch : null;
}

export interface MergeCalls {
  /** The library's save (`saveWork` in `library-actions.ts`): an upsert, so saving a kept paper twice keeps one row. */
  save: (id: string) => Promise<{ item: SavedWorkView }>;
  /** The library's change call (`updateSaved`). */
  update: (patch: { id: string; tags?: string[]; note?: string; status?: ReadStatus; lastPage?: number }) => Promise<{ item: SavedWorkView }>;
}

export interface MergeResult {
  merged: string[];
  failed: string[];
}

let inFlight: Promise<MergeResult> | null = null;

/**
 * Save every keep into the signed-in account, one paper at a time, and drop each from this browser once its save and
 * shelf change have both landed. A failed paper stays kept here. Concurrent calls share one run, so no paper is saved
 * twice by two mounts racing.
 */
export function mergeKeeps(calls: MergeCalls): Promise<MergeResult> {
  if (inFlight) return inFlight;
  const run = async (): Promise<MergeResult> => {
    const merged: string[] = [];
    const failed: string[] = [];
    // Oldest first, so the library's "added" order follows the order they were kept in.
    for (const keep of [...readKeeps()].reverse()) {
      try {
        const { item } = await calls.save(keep.id);
        const patch = mergePatch(item, keep);
        if (patch) {
          const { page, ...rest } = patch;
          await calls.update({ id: item.workId, ...rest, ...(page ? { lastPage: page } : {}) });
        }
        merged.push(keep.id);
        dropKeep(keep.id);
      } catch {
        // Left in this browser: the next sign-in, or the next page, tries again.
        failed.push(keep.id);
      }
    }
    return { merged, failed };
  };
  inFlight = run().finally(() => {
    inFlight = null;
  });
  return inFlight;
}

/** For tests: forget the shared read, so the next read comes from storage. */
export function resetKeepsCache(): void {
  snapshot = null;
}
