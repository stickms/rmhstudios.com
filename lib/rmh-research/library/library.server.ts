/**
 * The saved library's database work. Every query is scoped by the member's id, and every write to one paper names it
 * by `(userId, workId)`: that where clause is the ownership check, so a member can never reach another member's row.
 * The pure parts (tags, snapshot, cursor, view) are in `model.ts`; the handlers are `../api/research.library*.server.ts`.
 */
import type { Prisma } from '@prisma/client';
import type { z } from 'zod';
import type { Endpoint, ResOf } from '@/lib/contract/endpoint';
import { prisma } from '@/lib/prisma.server';
import type { CiteRecord } from '../cite-record';
import {
  LIBRARY_LIMITS,
  type LibraryListResponse,
  type LibrarySort,
  type LibraryTagCount,
  type ReadStatus,
  type SavedWorkView,
} from '../library.contract';
import { ScholarSourceError } from '../scholar/openalex.server';
import type { Work } from '../scholar/types';
import {
  adoptLibraryCasing,
  citationOf,
  cursorFor,
  decodeCursor,
  encodeCursor,
  keysetWhere,
  orderFor,
  snapshotOf,
  tagKey,
  toSavedWorkView,
  WITH_HIGHLIGHT_COUNT,
} from './model';
import type { libraryListQuery, libraryUpdateBody } from './schemas';

/**
 * What every library route answers with, success or refusal: the body is one member's own list, so no cache may store
 * it. `Vary: Cookie` is the wrapper's own private default, kept for a cache that ignores `private`.
 */
export const LIBRARY_NO_STORE = { 'Cache-Control': 'private, no-store', Vary: 'Cookie' } as const;

/** A contract's success body, type-checked against the contract as `implement` would, with the no-store headers. */
export function libraryJson<E extends Endpoint>(_contract: E, body: ResOf<E>): Response {
  return Response.json(body, { headers: LIBRARY_NO_STORE });
}

/** A refusal (`refusalBody(...)`) or error body, with the no-store headers. */
export function libraryRefusal(body: { error: string; [field: string]: unknown }, status: number): Response {
  return Response.json(body, { status, headers: LIBRARY_NO_STORE });
}

/** A source that failed or timed out: the paper may well exist, so this is not a 404. */
export function isSourceFailure(err: unknown): boolean {
  return (
    err instanceof ScholarSourceError ||
    (err instanceof Error && (err.name === 'TimeoutError' || err.name === 'AbortError'))
  );
}

/** The 502 body when saving needed the sources and they did not answer. */
export const SOURCES_DOWN = { error: 'The paper indexes did not answer. Try again in a moment.' } as const;

const DEFAULT_SORT: LibrarySort = 'updated';

function filterWhere(
  userId: string,
  f: { q?: string | undefined; tag?: string | undefined; status?: ReadStatus | undefined; field?: number | undefined },
): Prisma.ResearchSavedWorkWhereInput {
  const where: Prisma.ResearchSavedWorkWhereInput = { userId };
  if (f.status) where.status = f.status;
  if (f.field) where.fieldId = f.field;
  if (f.tag) where.tags = { has: f.tag };
  if (f.q) {
    const contains = { contains: f.q, mode: 'insensitive' } as const;
    where.OR = [{ title: contains }, { authors: contains }, { venue: contains }, { note: contains }];
  }
  return where;
}

/** The most used tags in the member's whole library, most used first, then A to Z. */
export async function topTags(userId: string): Promise<LibraryTagCount[]> {
  const rows = await prisma.$queryRaw<{ tag: string; count: number }[]>`
    SELECT t AS tag, COUNT(*)::int AS count
    FROM "research_saved_work", unnest("tags") AS t
    WHERE "userId" = ${userId}
    GROUP BY t
    ORDER BY count DESC, t ASC
    LIMIT ${LIBRARY_LIMITS.topTags}`;
  return rows.map((r) => ({ tag: r.tag, count: Number(r.count) }));
}

export type ListOutcome = { ok: true; page: LibraryListResponse } | { ok: false; reason: 'bad-cursor' };

export async function listLibrary(userId: string, query: z.infer<typeof libraryListQuery>): Promise<ListOutcome> {
  const sort = query.sort ?? DEFAULT_SORT;
  const limit = query.limit ?? LIBRARY_LIMITS.pageSize;
  const cursor = query.cursor ? decodeCursor(query.cursor, sort) : null;
  if (query.cursor && !cursor) return { ok: false, reason: 'bad-cursor' };
  const where = filterWhere(userId, query);
  const [rows, total, tags] = await Promise.all([
    prisma.researchSavedWork.findMany({
      where: cursor ? { AND: [where, keysetWhere(cursor)] } : where,
      orderBy: orderFor(sort),
      include: WITH_HIGHLIGHT_COUNT,
      // One row past the page says whether there is another page without a second count.
      take: limit + 1,
    }),
    prisma.researchSavedWork.count({ where }),
    topTags(userId),
  ]);
  const page = rows.slice(0, limit);
  const last = page[page.length - 1];
  return {
    ok: true,
    page: {
      items: page.map(toSavedWorkView),
      nextCursor: rows.length > limit && last ? encodeCursor(cursorFor(last, sort)) : null,
      total,
      tags,
    },
  };
}

export async function getSaved(userId: string, workId: string): Promise<SavedWorkView | null> {
  const row = await prisma.researchSavedWork.findUnique({
    where: { userId_workId: { userId, workId } },
    include: WITH_HIGHLIGHT_COUNT,
  });
  return row ? toSavedWorkView(row) : null;
}

export type SaveOutcome = { ok: true; item: SavedWorkView } | { ok: false; reason: 'full' };

/**
 * Save a paper the server has just read from the sources, or refresh the snapshot of one already saved. A re-save
 * writes only the source's columns, so the member's tags, note, status and place survive it.
 *
 * The cap is checked before the write, not in one statement with it, so two saves racing at the cap can both land.
 * That overshoots by a paper or two at worst, which a soft cap on a member's own list can afford.
 */
export async function saveWork(userId: string, work: Work): Promise<SaveOutcome> {
  const workId = work.id;
  const key = { userId_workId: { userId, workId } };
  const existing = await prisma.researchSavedWork.findUnique({ where: key, select: { id: true } });
  if (!existing) {
    const count = await prisma.researchSavedWork.count({ where: { userId } });
    if (count >= LIBRARY_LIMITS.papers) return { ok: false, reason: 'full' };
  }
  const snap = snapshotOf(work);
  // A `CiteRecord` is plain JSON (strings, numbers, nulls, arrays of strings); the interface only lacks the index
  // signature Prisma's JSON input type asks for.
  const data = { ...snap, citation: snap.citation as unknown as Prisma.InputJsonValue };
  const row = await prisma.researchSavedWork.upsert({
    where: key,
    create: { userId, workId, ...data },
    update: data,
    include: WITH_HIGHLIGHT_COUNT,
  });
  return { ok: true, item: toSavedWorkView(row) };
}

/**
 * The spelling each tag already has elsewhere in the member's library, by tag key. The paper being edited is left
 * out, so a member can still change the casing of a tag only that paper carries.
 */
async function libraryCasing(userId: string, workId: string, tags: readonly string[]): Promise<Map<string, string>> {
  if (!tags.length) return new Map();
  const keys = [...new Set(tags.map(tagKey))];
  const rows = await prisma.$queryRaw<{ tag: string }[]>`
    SELECT t AS tag, COUNT(*)::int AS uses
    FROM "research_saved_work", unnest("tags") AS t
    WHERE "userId" = ${userId} AND "workId" <> ${workId} AND lower(t) = ANY(${keys}::text[])
    GROUP BY t
    ORDER BY uses DESC, t ASC`;
  const casing = new Map<string, string>();
  // Most used spelling first, so where the library already holds two spellings the commoner one wins.
  for (const r of rows) if (!casing.has(tagKey(r.tag))) casing.set(tagKey(r.tag), r.tag);
  return casing;
}

export type LibraryPatch = Omit<z.infer<typeof libraryUpdateBody>, 'id'>;

/**
 * Change a saved paper. Null when the member has not saved it. A patch with nothing in it reads the paper back.
 * `updateMany` on (userId, workId) is the ownership check: another member's row, or no row, matches nothing.
 */
export async function updateSaved(userId: string, workId: string, patch: LibraryPatch): Promise<SavedWorkView | null> {
  const data: Prisma.ResearchSavedWorkUpdateManyMutationInput = {};
  if (patch.tags !== undefined) {
    data.tags = adoptLibraryCasing(patch.tags, await libraryCasing(userId, workId, patch.tags));
  }
  if (patch.note !== undefined) data.note = patch.note;
  if (patch.status !== undefined) data.status = patch.status;
  if (patch.lastPage !== undefined) data.lastPage = patch.lastPage;
  if (!Object.keys(data).length) return getSaved(userId, workId);
  const { count } = await prisma.researchSavedWork.updateMany({ where: { userId, workId }, data });
  return count ? getSaved(userId, workId) : null;
}

export async function removeSaved(userId: string, workId: string): Promise<boolean> {
  const { count } = await prisma.researchSavedWork.deleteMany({ where: { userId, workId } });
  return count > 0;
}

export interface ExportFilter {
  tag?: string | undefined;
  status?: ReadStatus | undefined;
  ids?: readonly string[] | undefined;
}

/** The citation snapshots of the papers the filter picks, oldest saved first, at most `LIBRARY_LIMITS.papers`. */
export async function exportRecords(userId: string, filter: ExportFilter): Promise<CiteRecord[]> {
  const where = filterWhere(userId, filter);
  if (filter.ids) where.workId = { in: [...filter.ids] };
  const rows = await prisma.researchSavedWork.findMany({
    where,
    orderBy: [{ createdAt: 'asc' }, { id: 'asc' }],
    take: LIBRARY_LIMITS.papers,
    select: { workId: true, title: true, year: true, venue: true, doi: true, citation: true },
  });
  return rows.map(citationOf);
}

/** One saved paper as the account export (`GET /api/account/export`) gives it: the member's own words and place. */
export interface LibraryExportRow {
  workId: string;
  title: string;
  authors: string;
  year: number | null;
  venue: string | null;
  doi: string | null;
  tags: string[];
  note: string;
  status: ReadStatus;
  lastPage: number | null;
  createdAt: string;
  updatedAt: string;
}

/**
 * The member's whole saved library for their data export, oldest saved first: the paper's snapshot with their tags,
 * private note, reading status and last page. No row id, no user id, and not the cached citation (it is rebuilt from
 * the same columns). Unpaged: a library holds about `LIBRARY_LIMITS.papers` papers at most.
 */
export async function exportLibraryForAccount(userId: string): Promise<LibraryExportRow[]> {
  const rows = await prisma.researchSavedWork.findMany({
    where: { userId },
    // The library's own quota bounds it; the cap only makes that explicit.
    take: LIBRARY_LIMITS.papers,
    orderBy: [{ createdAt: 'asc' }, { id: 'asc' }],
    select: {
      workId: true,
      title: true,
      authors: true,
      year: true,
      venue: true,
      doi: true,
      tags: true,
      note: true,
      status: true,
      lastPage: true,
      createdAt: true,
      updatedAt: true,
    },
  });
  return rows.map((r) => ({ ...r, createdAt: r.createdAt.toISOString(), updatedAt: r.updatedAt.toISOString() }));
}
