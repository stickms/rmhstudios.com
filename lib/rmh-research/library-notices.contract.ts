/**
 * The contract of the library's notices on saved papers (PR3, F7). Client-safe: types only. Kept apart from
 * `library.contract.ts`, which route modules reach at top level, so only the library page's notices load it. The
 * handler is `api/research.library.notices.server.ts`, the work `library/notices.server.ts`.
 */
import { endpoint } from '@/lib/contract/endpoint';
import type { Notice, NoticeGroup } from './scholar/notices';

/** A saved paper Crossref holds a notice about. */
export interface LibraryNotice {
  workId: string;
  title: string;
  doi: string;
  /** The banner the notices call for; null when they are only of other kinds (a new version, a reinstatement). */
  group: Exclude<NoticeGroup, 'other'> | null;
  /** Oldest first, as the paper page lists them. */
  notices: Notice[];
}

export interface LibraryNoticesResponse {
  /** Only the saved papers with at least one notice, most recently touched first. */
  items: LibraryNotice[];
  /** Saved papers that have a DOI, across the whole library. */
  withDoi: number;
  /** DOIs asked about (the 200 most recently touched papers with one), and how many Crossref answered for. */
  asked: number;
  resolved: number;
  /** True when the library holds more papers with a DOI than were read. */
  capped: boolean;
  status: 'ok' | 'partial' | 'down';
  /** ISO time of the answer. */
  readAt: string;
}

/**
 * The notices Crossref holds on the member's saved papers (retractions, concerns, corrections), for the library page.
 * Reads the 200 most recently touched papers with a DOI; shares the paper page's per-DOI cache. Never an OpenAlex
 * credit.
 */
export const libraryNoticesApi = endpoint<{
  res: LibraryNoticesResponse;
}>()({ method: 'GET', path: '/api/research/library/notices' });
