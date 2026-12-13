/**
 * Where a researcher's r-index lives between requests: one `ResearchAuthorMetric` row per OpenAlex author.
 *
 * A measurement takes from a few seconds to a few minutes (`r-index.server.ts`), so a request never waits for one.
 * `startRIndex` writes a queued row and hands the work to the `research.r-index` job; the page polls `readRIndex`,
 * which returns the row's state with its progress. A finished measurement is kept for `FRESH_DAYS` and then measured
 * again on the next request. Nothing here is about a member: the row is a public cache keyed by an OpenAlex id.
 */
import type { Prisma } from '@prisma/client';
import { orFallback } from '@/lib/errors/settle';
import { prisma } from '@/lib/prisma.server';
import { shortId } from './ids';
import { measureResearcher, emptyState } from './r-index.server';
import { getResearcher } from './openalex.server';
import type { RegisterEntry, RegisterPage, RIndexState } from './types';
import { fieldById } from './fields';

/** A finished measurement is served for this long before a request measures again. */
export const FRESH_DAYS = 30;
/** A queued or running row untouched for this long is taken as abandoned (a worker restart) and restarted. */
const STALE_RUN_MS = 15 * 60 * 1000;
/** Progress is written at most this often while a run is going. */
const PROGRESS_EVERY_MS = 1500;
/** New measurements started across the whole site in a day; past it a request is told to come back tomorrow. */
export const DAILY_STARTS = 400;

const DAY = 24 * 60 * 60 * 1000;

type Row = Prisma.ResearchAuthorMetricGetPayload<object>;

function asState(row: Row): RIndexState {
  const stored = (row.state ?? null) as RIndexState | null;
  const base = stored ?? emptyState(row.authorId, row.status as RIndexState['status']);
  return {
    ...base,
    authorId: row.authorId,
    status: row.status as RIndexState['status'],
    r: row.r,
    h: row.h ?? base.h,
    progress: { done: row.progressDone, total: row.progressTotal },
    computedAt: row.computedAt ? row.computedAt.toISOString() : null,
    error: row.error,
  };
}

/** The stored r-index of a researcher, finished or in progress, or `null` if the site has never measured them. */
export async function readRIndex(authorAddress: string): Promise<RIndexState | null> {
  const id = shortId(authorAddress);
  if (!id?.startsWith('A')) return null;
  const row = await prisma.researchAuthorMetric.findUnique({ where: { authorId: id } });
  return row ? asState(row) : null;
}

export type StartResult =
  | { ok: true; state: RIndexState; started: boolean }
  | { ok: false; reason: 'not-found' | 'busy' };

/**
 * Start (or join) a measurement. Returns the stored state when it is fresh or already running, so a second reader
 * never starts a second run. `enqueue` hands the author id to the job queue and resolves false when there is no
 * queue (local development without a database worker), in which case the run happens in this process.
 */
export async function startRIndex(
  authorAddress: string,
  now: Date,
  enqueue: (authorId: string) => Promise<boolean>,
): Promise<StartResult> {
  const id = shortId(authorAddress);
  if (!id?.startsWith('A')) return { ok: false, reason: 'not-found' };
  const existing = await prisma.researchAuthorMetric.findUnique({ where: { authorId: id } });
  if (existing) {
    const age = now.getTime() - (existing.computedAt?.getTime() ?? 0);
    if (existing.status === 'done' && age < FRESH_DAYS * DAY) return { ok: true, state: asState(existing), started: false };
    const moving = existing.status === 'queued' || existing.status === 'running';
    if (moving && now.getTime() - existing.updatedAt.getTime() < STALE_RUN_MS) {
      return { ok: true, state: asState(existing), started: false };
    }
  }
  const startedToday = await prisma.researchAuthorMetric.count({
    where: { requestedAt: { gte: new Date(now.getTime() - DAY) } },
  });
  if (startedToday >= DAILY_STARTS) return { ok: false, reason: 'busy' };

  const researcher = await getResearcher(id);
  if (!researcher) return { ok: false, reason: 'not-found' };
  const fields = {
    name: researcher.name.slice(0, 300),
    institution: researcher.institution?.name.slice(0, 300) ?? null,
    fieldId: researcher.fields[0]?.id ?? null,
    works: researcher.works,
    citations: researcher.citations,
    h: researcher.h,
    status: 'queued',
    progressDone: 0,
    progressTotal: 0,
    error: null,
    requestedAt: now,
  };
  const row = await prisma.researchAuthorMetric.upsert({
    where: { authorId: id },
    create: { authorId: id, ...fields },
    // A re-measure keeps the last answer on screen (r, state) until the new one lands.
    update: fields,
  });
  const queued = await enqueue(id);
  if (!queued) void runRIndex(id, now.getUTCFullYear());
  return { ok: true, state: asState(row), started: true };
}

/** Do one measurement and store it: what the job runs. Never throws; a failure is stored on the row. */
export async function runRIndex(authorId: string, year: number, signal?: AbortSignal): Promise<void> {
  let lastWrite = 0;
  try {
    await prisma.researchAuthorMetric.update({ where: { authorId }, data: { status: 'running' } });
    const done = await measureResearcher(authorId, {
      year,
      signal,
      onProgress: async (s) => {
        const t = Date.now();
        if (t - lastWrite < PROGRESS_EVERY_MS) return;
        lastWrite = t;
        await prisma.researchAuthorMetric.update({
          where: { authorId },
          data: {
            status: 'running',
            r: s.r,
            progressDone: s.progress.done,
            progressTotal: s.progress.total,
            state: s as unknown as Prisma.InputJsonValue,
          },
        });
      },
    });
    const computedAt = new Date();
    await prisma.researchAuthorMetric.update({
      where: { authorId },
      data: {
        status: 'done',
        r: done.r,
        h: done.h,
        progressDone: done.progress.done,
        progressTotal: done.progress.done,
        state: { ...done, computedAt: computedAt.toISOString() } as unknown as Prisma.InputJsonValue,
        computedAt,
        error: null,
      },
    });
  } catch (err) {
    const aborted = signal?.aborted === true;
    console.error(`[rmh-research] r-index for ${authorId} failed: ${err instanceof Error ? err.name : 'error'}`);
    await orFallback(
      prisma.researchAuthorMetric.update({
        where: { authorId },
        data: { status: 'failed', error: aborted ? 'The measurement was stopped.' : 'OpenAlex did not answer in time.' },
      }),
      null,
      { source: 'rmh-research:r-index-store' },
    );
  }
}

export interface RegisterQuery {
  field?: number | undefined;
  page: number;
  perPage: number;
}

/** Every researcher the site has finished measuring, highest r-index first. */
export async function listRegister(q: RegisterQuery): Promise<RegisterPage> {
  const where: Prisma.ResearchAuthorMetricWhereInput = { status: 'done', ...(q.field ? { fieldId: q.field } : {}) };
  const [total, rows] = await Promise.all([
    prisma.researchAuthorMetric.count({ where }),
    prisma.researchAuthorMetric.findMany({
      where,
      orderBy: [{ r: 'desc' }, { citations: 'desc' }],
      skip: (q.page - 1) * q.perPage,
      take: q.perPage,
      select: {
        authorId: true,
        name: true,
        institution: true,
        r: true,
        h: true,
        works: true,
        citations: true,
        fieldId: true,
        computedAt: true,
      },
    }),
  ]);
  const entries: RegisterEntry[] = rows.map((row) => {
    const f = fieldById(row.fieldId);
    return {
      id: row.authorId,
      name: row.name,
      institution: row.institution,
      r: row.r,
      h: row.h,
      works: row.works,
      citations: row.citations,
      field: f ? { id: f.id, name: f.name } : null,
      computedAt: (row.computedAt ?? new Date(0)).toISOString(),
    };
  });
  return { total, page: q.page, perPage: q.perPage, entries };
}
