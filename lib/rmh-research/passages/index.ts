/**
 * Key passages, stated limitations and headings from a PDF's own text (PR3, F1). Pure: the reader runs it in a Web
 * Worker over the items pdf.js already reads, so nothing is uploaded and nothing is asked of a model.
 */
import { layout, type Layout } from './layout';
import { readsAsEnglish } from './lexicon';
import { rankSentences } from './rank';
import { sentencesOf, type Sentence } from './sentences';
import type { Passage, PassageMode, PassageReport, PageItem } from './types';

export type * from './types';
export { foldChar, foldText, locateQuote, pageText, quoteKey, reanchor, textQuote } from './anchor';
export { markAbstract } from './abstract';
export { CUE_PHRASES, cueOf } from './cues';

/** Below this many eligible sentences there is too little running text to choose from. */
export const MIN_ELIGIBLE = 15;
/** Below this many characters across the pages read, the PDF has no usable text layer. */
export const MIN_CHARS = 200;
export const MAX_LIMITATIONS = 6;

function toPassage(s: Sentence): Passage {
  return { page: s.page, start: s.start, endPage: s.page, end: s.end, text: s.text, section: s.section, para: s.para, cue: s.cue };
}

function emptyReport(l: Layout, status: PassageReport['status'], extra: Partial<PassageReport['stats']> = {}): PassageReport {
  return {
    status,
    key: [],
    limitations: [],
    headings: l.headings,
    stats: {
      pages: l.pagesRead,
      pagesCapped: l.pagesCapped,
      sentences: 0,
      eligible: 0,
      capped: false,
      rankedAtOnce: 0,
      imrad: l.imrad,
      cuesApply: false,
      ms: 0,
      ...extra,
    },
  };
}

/** Limitations come from the discussion and conclusion first, then wherever else they are stated, in document order. */
const LATE = new Set(['discussion', 'conclusion']);

export function findPassages(pages: readonly (readonly PageItem[])[], mode: PassageMode): PassageReport {
  const l = layout(pages);
  if (mode === 'headings') return emptyReport(l, l.chars < MIN_CHARS ? 'no-text' : 'ok');
  if (l.chars < MIN_CHARS) return emptyReport(l, 'no-text');

  const sents = sentencesOf(l.paras, l.texts);
  const eligible = sents.filter((s) => s.eligible);
  const cuesApply = readsAsEnglish(eligible.slice(0, 200).map((s) => s.text).join(' '));
  if (eligible.length < MIN_ELIGIBLE) {
    return emptyReport(l, 'too-little-text', { sentences: sents.length, eligible: eligible.length, cuesApply });
  }

  const ranked = rankSentences(eligible, l.imrad, cuesApply);
  const key = ranked.picked.map((i) => toPassage(eligible[i]!));
  const limitations = cuesApply
    ? eligible
        .filter((s) => s.cue === 'limitation' || s.cue === 'future' || s.cue === 'uncertain')
        .map((s, order) => ({ s, order, late: s.kind !== null && LATE.has(s.kind) }))
        .sort((a, b) => Number(b.late) - Number(a.late) || a.order - b.order)
        .slice(0, MAX_LIMITATIONS)
        .map(({ s }) => toPassage(s))
    : [];

  return {
    status: 'ok',
    key,
    limitations,
    headings: l.headings,
    stats: {
      pages: l.pagesRead,
      pagesCapped: l.pagesCapped,
      sentences: sents.length,
      eligible: eligible.length,
      capped: ranked.capped,
      rankedAtOnce: ranked.rankedAtOnce,
      imrad: l.imrad,
      cuesApply,
      ms: 0,
    },
  };
}
