/**
 * The party journal's rules as plain data and pure functions (sprint 17, feature 02). Client-safe: no database, no zod.
 *
 * An entry is a title, a body of plain text, an optional session day and a pinned flag. A list reads the pinned entry
 * first, then newest session first (an entry with no day after every dated one), then newest written, then id. The
 * list is paged by a keyset cursor on exactly that order, so a page boundary can never repeat or skip an entry.
 */
import { parseDay } from '@/lib/calendar/tz';

/** Entries one party keeps. A write past it is refused with `PARTY_JOURNAL_LIMIT`. */
export const JOURNAL_MAX_ENTRIES = 500;
export const JOURNAL_TITLE_MAX = 120;
export const JOURNAL_BODY_MAX = 8000;
/** Entries one page of the list holds. */
export const JOURNAL_PAGE = 50;
/** How often the open journal asks again while the page is visible. */
export const JOURNAL_REFETCH_MS = 30_000;

const FIRST_YEAR = 2000;
const LAST_YEAR = 2100;

/** A real calendar day, `YYYY-MM-DD`, in a sane range. The game master's own day: no time zone is involved. */
export function isSessionDay(value: string): boolean {
  const day = parseDay(value);
  return day !== null && day.y >= FIRST_YEAR && day.y <= LAST_YEAR;
}

/** One line: control characters and line breaks become spaces, runs of spaces collapse, the ends are trimmed. */
export function cleanTitle(raw: string): string {
  return raw
    .replace(/\p{Cc}+/gu, ' ')
    .replace(/ {2,}/g, ' ')
    .trim();
}

/**
 * Plain text with its paragraphs kept: line endings become `\n`, other control characters go, three or more blank
 * lines become one blank line, the ends are trimmed. Nothing is turned into a link or markup.
 */
export function cleanBody(raw: string): string {
  return raw
    .replace(/\r\n?/g, '\n')
    .replace(/(?![\n\t])\p{Cc}/gu, '')
    .replace(/\n{3,}/g, '\n\n')
    .trim();
}

export interface JournalSortKey {
  sessionOn: string | null;
  /** Milliseconds since the epoch. */
  createdAt: number;
  id: string;
}

/** Newest session first, undated entries after dated ones, then newest written, then id: a total order. */
export function compareEntries(a: JournalSortKey, b: JournalSortKey): number {
  if (a.sessionOn !== b.sessionOn) {
    if (a.sessionOn === null) return 1;
    if (b.sessionOn === null) return -1;
    return a.sessionOn < b.sessionOn ? 1 : -1;
  }
  if (a.createdAt !== b.createdAt) return a.createdAt < b.createdAt ? 1 : -1;
  if (a.id === b.id) return 0;
  return a.id < b.id ? 1 : -1;
}

/** The order a reader sees: the pinned entry leads, the rest follow `compareEntries`. */
export function orderEntries<T extends JournalSortKey & { pinned: boolean }>(entries: readonly T[]): T[] {
  return [...entries].sort((a, b) => {
    if (a.pinned !== b.pinned) return a.pinned ? -1 : 1;
    return compareEntries(a, b);
  });
}

/**
 * The pin rule: at most one entry per party is pinned. Pinning `targetId` unpins every other pinned entry; the ids
 * returned are the ones the write must clear in the same transaction.
 */
export function entriesToUnpin(entries: readonly { id: string; pinned: boolean }[], targetId: string): string[] {
  return entries.filter((e) => e.pinned && e.id !== targetId).map((e) => e.id);
}

/** `<session day or ->_<created ms>_<id>`: the keyset position of the last entry a page held. */
export const JOURNAL_CURSOR_PATTERN = /^(\d{4}-\d{2}-\d{2}|-)_(\d{10,16})_([\w-]{1,40})$/;

export function encodeCursor(key: JournalSortKey): string {
  return `${key.sessionOn ?? '-'}_${key.createdAt}_${key.id}`;
}

export function decodeCursor(cursor: string): JournalSortKey | null {
  const m = JOURNAL_CURSOR_PATTERN.exec(cursor);
  if (!m) return null;
  const sessionOn = m[1] === '-' ? null : (m[1] ?? null);
  if (sessionOn !== null && !isSessionDay(sessionOn)) return null;
  return { sessionOn, createdAt: Number(m[2]), id: m[3] ?? '' };
}
