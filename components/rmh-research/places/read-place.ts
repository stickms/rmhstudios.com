/**
 * The place at /rmh-research/read, "Free to read", as data: the first sheet opens a PDF the reader has (a leaf, the
 * `?own=1` address) and the rest are the papers of the pulse that can be read in the site's own reader, each a leaf.
 * Pure: the page hands in the pulse's papers (already filtered to what the reader can open), the state of the pulse
 * and the words.
 *
 * A pulse that has not answered hangs the title and blanks. One that failed or had nothing readable still hangs the
 * PDF sheet, because opening a file needs no index; the document says the index did not answer. At most what the
 * wall holds.
 */
import type { WorkSummary } from '@/lib/rmh-research/scholar/types';
import { byline } from '../silo/silo-data';
import { placeIdOf, rankOf } from '../silo/place';
import { PLACE_ROWS, placeCapacity } from '../silo/silo-math';
import type { Place, PlaceSheet } from '../silo/silo-types';

export const READ = '/rmh-research/read';
export const READ_OWN = '/rmh-research/read?own=1';

export type ReadFeed =
  | { status: 'loading' }
  /** Answered, or failed: the papers there are (none when it failed). */
  | { status: 'ready'; papers: readonly WorkSummary[] };

export interface ReadPlaceWords {
  /** "Free to read". */
  title: string;
  /** "Papers you can read here". */
  line: string;
  lobby: string;
  reports: string;
  library: string;
  /** The kind line of the PDF sheet and of a paper's sheet. */
  page: string;
  paper: string;
  /** "Read a PDF you have". */
  own: string;
  /** What the PDF sheet says about the file. */
  ownNote: string;
  untitled: string;
  etAl: string;
  field(id: number): string;
}

/** The free-to-read place. `papers` are the pulse's, in order; each needs an address the reader opens. */
export function readPlace(feed: ReadFeed, words: ReadPlaceWords): Place {
  const id = placeIdOf(READ) ?? READ;
  const base = {
    id,
    title: words.title,
    line: words.line,
    back: [{ href: '/rmh-research', title: words.lobby }],
    prev: { href: '/rmh-research/reports', title: words.reports },
    next: { href: '/rmh-research/library', title: words.library },
    rank: rankOf(id),
  };
  if (feed.status === 'loading') return { ...base, sheets: [], state: 'loading' };

  const own: PlaceSheet = {
    role: 'leaf',
    target: { kind: 'href', href: READ_OWN },
    record: { id: 'read:own', kind: words.page, title: words.own, meta: '', note: words.ownNote, open: 'go' },
  };
  const seen = new Set<string>();
  const papers: PlaceSheet[] = [];
  for (const w of feed.papers) {
    if (seen.has(w.id)) continue;
    seen.add(w.id);
    const note = w.field ? words.field(w.field.id) || w.field.name : '';
    papers.push({
      role: 'leaf',
      target: { kind: 'reader', workId: w.id },
      record: {
        id: `read:paper:${w.id}`,
        kind: words.paper,
        title: w.title.trim() || words.untitled,
        meta: byline(
          w.authors.map((a) => a.name),
          w.moreAuthors,
          w.year,
          w.venue,
          words.etAl,
        ),
        ...(note ? { note } : {}),
        open: 'go',
      },
    });
  }
  return { ...base, sheets: [own, ...papers.slice(0, placeCapacity(PLACE_ROWS) - 1)], state: 'ready' };
}
