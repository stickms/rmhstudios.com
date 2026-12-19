/**
 * The place at /rmh-research/reports, as data: the three reports written here and the page of sources and credits
 * they stand on, each a leaf sheet that opens as a readable paper. Fixed: nothing is asked of a server, so the place
 * is always ready. The sheets carry a name and a kind and nothing more. The line says what the place holds. Pure: the page hands in the words.
 */
import { rankOf } from '../silo/place';
import type { Place, PlaceSheet } from '../silo/silo-types';

export const REPORTS_PLACE_ID = '/rmh-research/reports';

export interface ReportsPlaceWords {
  title: string;
  line: string;
  lobby: string;
  /** The ring's neighbours. */
  researchers: string;
  reader: string;
  /** The kind lines: "Report", and "Sources" for the sheet of sources and credits. */
  report: string;
  sources: string;
  psychology: string;
  featureLeak: string;
  optimization: string;
  sourcesTitle: string;
}

export function reportsPlace(words: ReportsPlaceWords): Place {
  const leaf = (page: 'psychology' | 'feature-leak' | 'optimization' | 'sources', kind: string, title: string): PlaceSheet => ({
    role: 'leaf',
    target: { kind: 'page', page },
    record: { id: `reports:page:${page}`, kind, title, meta: '', open: 'go' },
  });
  return {
    id: REPORTS_PLACE_ID,
    title: words.title,
    line: words.line,
    back: [{ href: '/rmh-research', title: words.lobby }],
    prev: { href: '/rmh-research/authors', title: words.researchers },
    next: { href: '/rmh-research/read', title: words.reader },
    sheets: [
      leaf('psychology', words.report, words.psychology),
      leaf('feature-leak', words.report, words.featureLeak),
      leaf('optimization', words.report, words.optimization),
      leaf('sources', words.sources, words.sourcesTitle),
    ],
    state: 'ready',
    rank: rankOf(REPORTS_PLACE_ID),
  };
}
