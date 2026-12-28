/**
 * The pure parts of highlights: the view a row becomes, and the quote bank, every passage a member kept with its
 * paper's citation, as Markdown or CSV. No database and no network, so it is tested directly.
 */
import type { Db } from '@/lib/db';
import type { CiteRecord } from '../cite-record';
import { formatCitation, type CiteStyle } from '../cite';
import {
  HIGHLIGHT_ORIGINS,
  HIGHLIGHT_TAGS,
  type HighlightExportFormat,
  type HighlightOrigin,
  type HighlightTag,
  type HighlightView,
} from '../highlights.contract';

type ResearchHighlight = Db.Row<'researchHighlight'>;

const asTag = (t: string): HighlightTag => ((HIGHLIGHT_TAGS as readonly string[]).includes(t) ? (t as HighlightTag) : 'none');
const asOrigin = (o: string): HighlightOrigin =>
  (HIGHLIGHT_ORIGINS as readonly string[]).includes(o) ? (o as HighlightOrigin) : 'member';

export function toHighlightView(row: ResearchHighlight, workId: string): HighlightView {
  return {
    id: row.id,
    workId,
    page: row.page,
    startOffset: row.startOffset,
    endPage: row.endPage,
    endOffset: row.endOffset,
    exact: row.exact,
    prefix: row.prefix,
    suffix: row.suffix,
    section: row.section,
    origin: asOrigin(row.origin),
    tag: asTag(row.tag),
    note: row.note,
    createdAt: row.createdAt.toISOString(),
    updatedAt: row.updatedAt.toISOString(),
  };
}

/** One kept passage with what the quote bank prints beside it. */
export interface QuoteRow {
  page: number;
  section: string | null;
  exact: string;
  note: string;
  tag: string;
  origin: string;
  createdAt: Date;
}

/** One saved paper and its kept passages, in the order the bank lists them. */
export interface QuotePaper {
  citation: CiteRecord;
  quotes: QuoteRow[];
}

/** Markdown's inline punctuation, escaped so a quote or a note reads as written and never as formatting. */
export function escapeMarkdown(text: string): string {
  return text.replace(/[\\`*_[\]<>#|]/g, (c) => `\\${c}`);
}

/** One CSV field (RFC 4180): quoted when it holds a comma, quote or line break, quotes doubled. */
export function csvField(value: string | number | null): string {
  const s = value === null ? '' : String(value);
  // A leading = + - @ would be read as a formula by a spreadsheet; a tab-free apostrophe keeps it text.
  const safe = /^[=+\-@]/.test(s) ? `'${s}` : s;
  return /[",\r\n]/.test(safe) ? `"${safe.replace(/"/g, '""')}"` : safe;
}

const oneLine = (s: string) => s.replace(/\s+/g, ' ').trim();

/** The bank as Markdown: each paper's reference, then each passage as a block quote with its page and section. */
function markdownBank(papers: readonly QuotePaper[], style: CiteStyle): string {
  const out: string[] = ['# Quotes kept in RMH Research', ''];
  for (const paper of papers) {
    out.push(`## ${escapeMarkdown(oneLine(paper.citation.title))}`, '', escapeMarkdown(formatCitation(paper.citation, style)), '');
    for (const q of paper.quotes) {
      out.push(`> ${escapeMarkdown(oneLine(q.exact))}`, '');
      const where = q.section ? `p. ${q.page}, ${escapeMarkdown(oneLine(q.section))}` : `p. ${q.page}`;
      out.push(q.origin === 'passage' ? `${where} (chosen by the passages method)` : where, '');
      if (q.tag !== 'none') out.push(`Tag: ${q.tag}`, '');
      if (q.note.trim()) out.push(`Note: ${escapeMarkdown(oneLine(q.note))}`, '');
    }
  }
  return out.join('\n');
}

const CSV_COLUMNS = ['paper', 'year', 'doi', 'page', 'section', 'quote', 'note', 'tag', 'origin', 'created'] as const;

/** The bank as CSV, one row a passage, with a header row. Lines end in CRLF, as RFC 4180 asks. */
function csvBank(papers: readonly QuotePaper[]): string {
  const rows = [CSV_COLUMNS.join(',')];
  for (const paper of papers) {
    for (const q of paper.quotes) {
      rows.push(
        [
          oneLine(paper.citation.title),
          paper.citation.year,
          paper.citation.ids.doi,
          q.page,
          q.section,
          q.exact,
          q.note,
          q.tag,
          q.origin,
          q.createdAt.toISOString(),
        ]
          .map(csvField)
          .join(','),
      );
    }
  }
  return `${rows.join('\r\n')}\r\n`;
}

export interface QuoteBankFile {
  text: string;
  mime: string;
  ext: HighlightExportFormat;
}

export function quoteBank(papers: readonly QuotePaper[], format: HighlightExportFormat, style: CiteStyle): QuoteBankFile {
  return format === 'csv'
    ? { text: csvBank(papers), mime: 'text/csv', ext: 'csv' }
    : { text: markdownBank(papers, style), mime: 'text/markdown', ext: 'md' };
}
