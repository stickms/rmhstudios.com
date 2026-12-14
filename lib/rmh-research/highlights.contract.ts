/**
 * Contracts of the reader's highlights and margin notes. Client-safe: types and a few constants only. The schemas are
 * in `highlights/schemas.ts`, the database work in `highlights/highlights.server.ts`, the handlers in
 * `api/research.highlights*.server.ts`. Every route needs a signed-in member and answers `Cache-Control: private,
 * no-store`, because each body is one member's own marks.
 *
 * A highlight belongs to a paper in the member's library: marking a passage in a paper they have not saved saves the
 * paper first, and removing the paper removes its highlights. It is anchored twice over: a TextQuote (the passage and
 * a little context either side) and a TextPosition hint (page and offsets into the page's text as the reader joins
 * it), so it is found again when a copy's offsets drift.
 */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type {
  highlightCreateBody,
  highlightExportQuery,
  highlightIdQuery,
  highlightListQuery,
  highlightUpdateBody,
} from './highlights/schemas';

/** The member's own word for a passage. Shown as theirs, never as the paper's. */
export const HIGHLIGHT_TAGS = ['none', 'finding', 'limitation', 'method', 'question'] as const;
export type HighlightTag = (typeof HIGHLIGHT_TAGS)[number];

/** `member`: selected in the reader. `passage`: a sentence the passages method chose, kept by the member. */
export const HIGHLIGHT_ORIGINS = ['member', 'passage'] as const;
export type HighlightOrigin = (typeof HIGHLIGHT_ORIGINS)[number];

/** The limits the server holds highlights to, so the reader can say them before it is refused. */
export const HIGHLIGHT_LIMITS = {
  perPaper: 2000,
  perMember: 20_000,
  exact: 2000,
  minExact: 3,
  context: 64,
  note: 4000,
  section: 200,
  page: 100_000,
  offset: 10_000_000,
} as const;

/** The quote-bank files the export writes. */
export const HIGHLIGHT_EXPORT_FORMATS = ['md', 'csv'] as const;
export type HighlightExportFormat = (typeof HIGHLIGHT_EXPORT_FORMATS)[number];

/** One highlight as the reader shows it. Dates are ISO strings. */
export interface HighlightView {
  id: string;
  workId: string;
  page: number;
  startOffset: number;
  endPage: number;
  endOffset: number;
  exact: string;
  prefix: string;
  suffix: string;
  section: string | null;
  origin: HighlightOrigin;
  tag: HighlightTag;
  note: string;
  createdAt: string;
  updatedAt: string;
}

/** The member's highlights on one saved paper, by page then place on the page. Empty when the paper is not saved. */
export const highlightListApi = endpoint<{
  query: z.infer<typeof highlightListQuery>;
  res: { items: HighlightView[] };
}>()({ method: 'GET', path: '/api/research/highlights' });

/**
 * Mark a passage. When the paper is not in the member's library it is saved first, and `saved` is true: the reader
 * says so. 404 when no index knows the paper, 502 when the sources did not answer (nothing is written), 413
 * `QUOTA_EXCEEDED` past `HIGHLIGHT_LIMITS` or the library's own cap.
 */
export const highlightCreateApi = endpoint<{
  body: z.infer<typeof highlightCreateBody>;
  res: { item: HighlightView; saved: boolean };
}>()({ method: 'POST', path: '/api/research/highlights' });

/** Change a highlight's note or tag. 404 when it is not the member's. */
export const highlightUpdateApi = endpoint<{
  body: z.infer<typeof highlightUpdateBody>;
  res: { item: HighlightView };
}>()({ method: 'PATCH', path: '/api/research/highlights' });

/** Delete a highlight. `removed` is false when it was not the member's, or was already gone. */
export const highlightDeleteApi = endpoint<{
  query: z.infer<typeof highlightIdQuery>;
  res: { removed: boolean };
}>()({ method: 'DELETE', path: '/api/research/highlights' });

/**
 * Every quote the member kept, with its paper's citation, page and section, as a Markdown or CSV attachment named
 * `rmh-research-quotes.<ext>`. Filtered by the member's tag. Link to `highlightExportUrl(...)`, or fetch it, rather
 * than calling `api()`.
 */
export const highlightExportApi = endpoint<{
  query: z.infer<typeof highlightExportQuery>;
  res: Blob;
}>()({ method: 'GET', path: '/api/research/highlights/export' });

/** The quote-bank download's address, for a plain link. */
export function highlightExportUrl(format: HighlightExportFormat, opts: { style?: string; tag?: HighlightTag } = {}): string {
  const q = new URLSearchParams({ format });
  if (opts.style) q.set('style', opts.style);
  if (opts.tag && opts.tag !== 'none') q.set('tag', opts.tag);
  return `${highlightExportApi.path}?${q.toString()}`;
}
