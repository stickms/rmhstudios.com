/**
 * Highlights' database work. Every query is scoped by the member's id: a highlight is read, changed or deleted with
 * `{ id, userId }` in its where clause, so another member's id matches nothing and answers 404. The pure parts (the
 * view, the quote bank) are in `model.ts`; the handlers are `../api/research.highlights*.server.ts`.
 *
 * A highlight belongs to a saved paper. Marking a passage in a paper the member has not saved saves it first, through
 * the library's own `saveWork`, so the library stays the one place a paper's state lives.
 */
import type { z } from 'zod';
import { prisma } from '@/lib/prisma.server';
import type { CiteStyle } from '../cite';
import { HIGHLIGHT_LIMITS, type HighlightExportFormat, type HighlightTag, type HighlightView } from '../highlights.contract';
import { isSourceFailure, saveWork } from '../library/library.server';
import { citationOf, isSavedWorkId } from '../library/model';
import { fullWork } from '../scholar/service.server';
import { quoteBank, toHighlightView, type QuoteBankFile, type QuotePaper } from './model';
import type { highlightCreateBody, highlightUpdateBody } from './schemas';

/** The member's highlights on one paper, by page and place; empty when the paper is not saved. */
export async function listHighlights(userId: string, workId: string): Promise<HighlightView[]> {
  const saved = await prisma.researchSavedWork.findUnique({
    where: { userId_workId: { userId, workId } },
    select: { id: true },
  });
  if (!saved) return [];
  const rows = await prisma.researchHighlight.findMany({
    where: { userId, savedWorkId: saved.id },
    orderBy: [{ page: 'asc' }, { startOffset: 'asc' }, { createdAt: 'asc' }],
    take: HIGHLIGHT_LIMITS.perPaper,
  });
  return rows.map((r) => toHighlightView(r, workId));
}

export type CreateOutcome =
  | { ok: true; item: HighlightView; saved: boolean }
  | { ok: false; reason: 'not-found' | 'sources-down' | 'library-full' | 'paper-full' | 'member-full' };

/**
 * Mark a passage. The paper is found in the member's library, or read from the sources and saved; then the quotas
 * are counted and the row written. A source that does not answer writes nothing.
 *
 * The quotas are checked before the insert, not in one statement with it, so two writes racing at a cap can both
 * land. That overshoots by a row or two at worst, which a soft cap on a member's own marks can afford.
 */
export async function createHighlight(userId: string, body: z.infer<typeof highlightCreateBody>): Promise<CreateOutcome> {
  let saved = false;
  let row = await prisma.researchSavedWork.findUnique({
    where: { userId_workId: { userId, workId: body.work } },
    select: { id: true, workId: true },
  });
  if (!row) {
    let work;
    try {
      work = await fullWork(body.work);
    } catch (err) {
      if (!isSourceFailure(err)) throw err;
      return { ok: false, reason: 'sources-down' };
    }
    if (!work || !isSavedWorkId(work.id)) return { ok: false, reason: 'not-found' };
    const res = await saveWork(userId, work);
    if (!res.ok) return { ok: false, reason: 'library-full' };
    row = await prisma.researchSavedWork.findUnique({
      where: { userId_workId: { userId, workId: res.item.workId } },
      select: { id: true, workId: true },
    });
    if (!row) return { ok: false, reason: 'not-found' };
    saved = true;
  }
  const [onPaper, overall] = await Promise.all([
    prisma.researchHighlight.count({ where: { userId, savedWorkId: row.id } }),
    prisma.researchHighlight.count({ where: { userId } }),
  ]);
  if (onPaper >= HIGHLIGHT_LIMITS.perPaper) return { ok: false, reason: 'paper-full' };
  if (overall >= HIGHLIGHT_LIMITS.perMember) return { ok: false, reason: 'member-full' };
  const created = await prisma.researchHighlight.create({
    data: {
      userId,
      savedWorkId: row.id,
      page: body.page,
      startOffset: body.startOffset,
      endPage: body.endPage,
      endOffset: body.endOffset,
      exact: body.exact,
      prefix: body.prefix,
      suffix: body.suffix,
      section: body.section ?? null,
      origin: body.origin,
      tag: body.tag ?? 'none',
      note: body.note ?? '',
    },
  });
  return { ok: true, item: toHighlightView(created, row.workId), saved };
}

/** Change a highlight's note or tag. Null when it is not the member's. */
export async function updateHighlight(
  userId: string,
  body: z.infer<typeof highlightUpdateBody>,
): Promise<HighlightView | null> {
  const data: { note?: string; tag?: HighlightTag } = {};
  if (body.note !== undefined) data.note = body.note;
  if (body.tag !== undefined) data.tag = body.tag;
  const { count } = Object.keys(data).length
    ? await prisma.researchHighlight.updateMany({ where: { id: body.id, userId }, data })
    : { count: 1 };
  if (!count) return null;
  const row = await prisma.researchHighlight.findFirst({
    where: { id: body.id, userId },
    include: { savedWork: { select: { workId: true } } },
  });
  return row ? toHighlightView(row, row.savedWork.workId) : null;
}

export async function deleteHighlight(userId: string, id: string): Promise<boolean> {
  const { count } = await prisma.researchHighlight.deleteMany({ where: { id, userId } });
  return count > 0;
}

/**
 * The member's kept passages, grouped by paper (oldest saved first) and ordered by page, as a quote bank. Bounded at
 * `HIGHLIGHT_LIMITS.perMember`, the most a member can keep.
 */
export async function exportQuoteBank(
  userId: string,
  opts: { format: HighlightExportFormat; style: CiteStyle; tag?: HighlightTag | undefined },
): Promise<QuoteBankFile> {
  const rows = await prisma.researchHighlight.findMany({
    where: { userId, ...(opts.tag ? { tag: opts.tag } : {}) },
    orderBy: [{ savedWork: { createdAt: 'asc' } }, { savedWorkId: 'asc' }, { page: 'asc' }, { startOffset: 'asc' }],
    take: HIGHLIGHT_LIMITS.perMember,
    select: {
      page: true,
      section: true,
      exact: true,
      note: true,
      tag: true,
      origin: true,
      createdAt: true,
      savedWorkId: true,
      savedWork: { select: { workId: true, title: true, year: true, venue: true, doi: true, citation: true } },
    },
  });
  const papers: QuotePaper[] = [];
  let current: { id: string; paper: QuotePaper } | null = null;
  for (const r of rows) {
    if (!current || current.id !== r.savedWorkId) {
      current = { id: r.savedWorkId, paper: { citation: citationOf(r.savedWork), quotes: [] } };
      papers.push(current.paper);
    }
    current.paper.quotes.push(r);
  }
  return quoteBank(papers, opts.format, opts.style);
}

/** One highlight as the account export (`GET /api/account/export`) gives it. */
export interface HighlightExportRow {
  workId: string;
  title: string;
  page: number;
  section: string | null;
  exact: string;
  note: string;
  tag: string;
  origin: string;
  createdAt: string;
  updatedAt: string;
}

/**
 * The member's highlights and notes for their data export, oldest first: the paper they belong to, the passage, their
 * note and tag. No row id and no user id. Bounded at `HIGHLIGHT_LIMITS.perMember`, the most a member can keep.
 */
export async function exportHighlightsForAccount(userId: string): Promise<HighlightExportRow[]> {
  const rows = await prisma.researchHighlight.findMany({
    where: { userId },
    take: HIGHLIGHT_LIMITS.perMember,
    orderBy: [{ createdAt: 'asc' }, { id: 'asc' }],
    select: {
      page: true,
      section: true,
      exact: true,
      note: true,
      tag: true,
      origin: true,
      createdAt: true,
      updatedAt: true,
      savedWork: { select: { workId: true, title: true } },
    },
  });
  return rows.map(({ savedWork, createdAt, updatedAt, ...r }) => ({
    workId: savedWork.workId,
    title: savedWork.title,
    ...r,
    createdAt: createdAt.toISOString(),
    updatedAt: updatedAt.toISOString(),
  }));
}
