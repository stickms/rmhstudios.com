/**
 * Highlights' pure parts (user data): a stored row maps to the view the reader shows, the schemas hold every field to
 * its limit, and the quote bank a member downloads keeps their words exactly, in order, with each paper's citation.
 */
import type { Db } from '@/lib/db';
import { describe, expect, it } from 'vitest';
import { formatCitation } from '../cite';
import type { CiteRecord } from '../cite-record';
import { HIGHLIGHT_LIMITS } from '../highlights.contract';
import { csvField, escapeMarkdown, quoteBank, toHighlightView, type QuotePaper } from '../highlights/model';
import { highlightCreateBody, highlightExportQuery, highlightUpdateBody } from '../highlights/schemas';

type ResearchHighlight = Db.Row<'researchHighlight'>;

const REC: CiteRecord = {
  id: 'W2045435533',
  title: 'A Programmable Dual-RNA-Guided DNA Endonuclease in Adaptive Bacterial Immunity',
  authors: ['Martin Jinek', 'Jennifer A. Doudna'],
  moreAuthors: false,
  year: 2012,
  date: '2012-08-17',
  type: 'article',
  venue: 'Science',
  publisher: 'AAAS',
  biblio: { volume: '337', issue: '6096', firstPage: '816', lastPage: '821' },
  ids: { openalex: 'W2045435533', doi: '10.1126/science.1225829', pmid: null, pmcid: null, arxiv: null },
  url: 'https://doi.org/10.1126/science.1225829',
};

const ROW: ResearchHighlight = {
  id: 'clx0hl0000001',
  userId: 'user-1',
  savedWorkId: 'clx0row0000001',
  page: 3,
  startOffset: 120,
  endPage: 3,
  endOffset: 188,
  exact: 'Cas9 can be programmed with a single RNA',
  prefix: 'we show that ',
  suffix: ' to cleave',
  section: 'Results',
  origin: 'member',
  tag: 'finding',
  note: 'The claim the rest rests on.',
  createdAt: new Date('2026-12-14T01:00:00.000Z'),
  updatedAt: new Date('2026-12-14T02:00:00.000Z'),
};

const BASE = {
  work: 'W2045435533',
  page: 3,
  startOffset: 120,
  endPage: 3,
  endOffset: 188,
  exact: 'Cas9 can be programmed with a single RNA',
  origin: 'member' as const,
};

describe('view', () => {
  it('maps a row to the view with ISO dates and the paper address', () => {
    expect(toHighlightView(ROW, 'W2045435533')).toEqual({
      id: 'clx0hl0000001',
      workId: 'W2045435533',
      page: 3,
      startOffset: 120,
      endPage: 3,
      endOffset: 188,
      exact: ROW.exact,
      prefix: 'we show that ',
      suffix: ' to cleave',
      section: 'Results',
      origin: 'member',
      tag: 'finding',
      note: 'The claim the rest rests on.',
      createdAt: '2026-12-14T01:00:00.000Z',
      updatedAt: '2026-12-14T02:00:00.000Z',
    });
  });

  it('reads an unknown stored tag or origin as the default, never as something the member did not choose', () => {
    const v = toHighlightView({ ...ROW, tag: 'important', origin: 'ai' }, 'W1');
    expect(v.tag).toBe('none');
    expect(v.origin).toBe('member');
  });
});

describe('schemas', () => {
  it('takes a passage and fills the context defaults', () => {
    const b = highlightCreateBody.parse(BASE);
    expect(b.prefix).toBe('');
    expect(b.suffix).toBe('');
    expect(b.work).toBe('W2045435533');
  });

  it('refuses a passage that ends before it starts, or runs back a page', () => {
    expect(highlightCreateBody.safeParse({ ...BASE, endOffset: 100 }).success).toBe(false);
    expect(highlightCreateBody.safeParse({ ...BASE, page: 4, endPage: 3 }).success).toBe(false);
    expect(highlightCreateBody.safeParse({ ...BASE, endPage: 4, endOffset: 2 }).success).toBe(true);
  });

  it('holds the passage, context, note and section to their limits', () => {
    expect(highlightCreateBody.safeParse({ ...BASE, exact: 'ab' }).success).toBe(false);
    expect(highlightCreateBody.safeParse({ ...BASE, exact: 'x'.repeat(HIGHLIGHT_LIMITS.exact + 1) }).success).toBe(false);
    expect(highlightCreateBody.safeParse({ ...BASE, prefix: 'x'.repeat(65) }).success).toBe(false);
    expect(highlightCreateBody.safeParse({ ...BASE, note: 'x'.repeat(4001) }).success).toBe(false);
    expect(highlightCreateBody.safeParse({ ...BASE, section: 'x'.repeat(201) }).success).toBe(false);
    expect(highlightCreateBody.safeParse({ ...BASE, page: 0 }).success).toBe(false);
  });

  it('takes only the five tags and the two origins', () => {
    expect(highlightCreateBody.safeParse({ ...BASE, tag: 'important' }).success).toBe(false);
    expect(highlightCreateBody.safeParse({ ...BASE, origin: 'ai' }).success).toBe(false);
    expect(highlightUpdateBody.safeParse({ id: 'clx0hl0000001', tag: 'question' }).success).toBe(true);
    expect(highlightUpdateBody.safeParse({ id: 'not an id', tag: 'question' }).success).toBe(false);
  });

  it('exports in Markdown or CSV, in a style the citer knows', () => {
    expect(highlightExportQuery.parse({ format: 'md', style: 'mla' })).toEqual({ format: 'md', style: 'mla' });
    expect(highlightExportQuery.safeParse({ format: 'docx' }).success).toBe(false);
    expect(highlightExportQuery.safeParse({ format: 'md', style: 'ieee' }).success).toBe(false);
  });
});

const PAPERS: QuotePaper[] = [
  {
    citation: REC,
    quotes: [
      { page: 3, section: 'Results', exact: 'Cas9 *cuts* [both] strands', note: 'Use in > intro_', tag: 'finding', origin: 'member', createdAt: new Date('2026-12-14T01:00:00Z') },
      { page: 5, section: null, exact: 'A second, "quoted" passage,\nover two lines', note: '', tag: 'none', origin: 'passage', createdAt: new Date('2026-12-14T02:00:00Z') },
    ],
  },
  {
    citation: { ...REC, id: 'W2', title: 'Another paper', ids: { ...REC.ids, doi: null } },
    quotes: [{ page: 1, section: 'Abstract', exact: '=SUM(A1) is not a formula here', note: '', tag: 'none', origin: 'member', createdAt: new Date('2026-12-14T03:00:00Z') }],
  },
];

describe('quote bank', () => {
  it('Markdown: each paper under its title and citation, each quote with its page, escaped', () => {
    const md = quoteBank(PAPERS, 'md', 'apa').text;
    expect(md).toContain(escapeMarkdown(formatCitation(REC, 'apa')));
    expect(md).toContain('> Cas9 \\*cuts\\* \\[both\\] strands');
    expect(md).toContain('p. 3, Results');
    expect(md).toContain('Note: Use in \\> intro\\_');
    expect(md).toContain('Tag: finding');
    expect(md).toContain('p. 5 (chosen by the passages method)');
    // the papers and their quotes stay in the order given
    expect(md.indexOf('Cas9')).toBeLessThan(md.indexOf('A second'));
    expect(md.indexOf('A second')).toBeLessThan(md.indexOf('## Another paper'));
  });

  it('CSV: a header, one row a quote, RFC 4180 quoting, CRLF lines', () => {
    const file = quoteBank(PAPERS, 'csv', 'apa');
    expect(file.ext).toBe('csv');
    const lines = file.text.split('\r\n');
    expect(lines[0]).toBe('paper,year,doi,page,section,quote,note,tag,origin,created');
    expect(file.text).toContain('"A second, ""quoted"" passage,\nover two lines"');
    expect(lines[lines.length - 1]).toBe('');
    // a leading = is kept as text, not run as a formula
    expect(file.text).toContain(`'=SUM(A1) is not a formula here`);
  });

  it('csvField quotes only when it must', () => {
    expect(csvField('plain')).toBe('plain');
    expect(csvField('a,b')).toBe('"a,b"');
    expect(csvField('say "hi"')).toBe('"say ""hi"""');
    expect(csvField(null)).toBe('');
    expect(csvField(2012)).toBe('2012');
  });
});
