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
import { admitJobStart, estimateRIndex, nextMidnightUtc } from './net/budget-policy';
import { budgetSnapshot } from './net/budget.server';
import { SourceError } from './net/http.server';
import { measureResearcher, emptyState } from './r-index.server';
import { getResearcher } from './openalex.server';
import type { RegisterEntry, RegisterPage, RIndexErrorCode, RIndexState } from './types';
import { fieldById } from './fields';

/** A finished measurement is served for this long before a request measures again. */
export const FRESH_DAYS = 30;
/** A queued or running row untouched for this long is taken as abandoned (a worker restart) and restarted. */
const STALE_RUN_MS = 15 * 60 * 1000;
/** Progress is written at most this often while a run is going. */
const PROGRESS_EVERY_MS = 1500;
/** New measurements started across the whole site in a day; past it a request is told to come back tomorrow. */
export const DAILY_STARTS = 100;
/** How long the job queue lets one run go before it expires it (`r-index-jobs.server.ts`). */
export const RUN_EXPIRE_MS = 60 * 60 * 1000;
/** A run that waits for the OpenAlex day starts this long after the reset, plus a spread of up to `WAIT_SPREAD_MS`. */
const WAIT_AFTER_RESET_MS = 5 * 60 * 1000;
const WAIT_SPREAD_MS = 15 * 60 * 1000;

const DAY = 24 * 60 * 60 * 1000;
const ERROR_CODES: readonly RIndexErrorCode[] = ['allowance', 'timeout', 'stopped', 'source'];

type Row = Prisma.ResearchAuthorMetricGetPayload<object>;

/** Enqueue a run, now or after a time. Resolves false when there is no queue (local development). */
export type EnqueueRIndex = (authorId: string, opts?: { startAfter?: Date }) => Promise<boolean>;

/**
 * When a run that waits for the OpenAlex reset starts: 5 minutes after it, plus a spread so the runs waiting on one
 * reset do not all start in the same minute. The spread comes from the author id, so it is stable for one researcher.
 */
export function waitingStart(reopensAt: number, authorId: string): Date {
  let hash = 0;
  for (const ch of authorId) hash = (hash * 31 + ch.charCodeAt(0)) % 1_000_003;
  return new Date(reopensAt + WAIT_AFTER_RESET_MS + (hash % (WAIT_SPREAD_MS / 1000)) * 1000);
}

function asState(row: Row): RIndexState {
  const stored = (row.state ?? null) as RIndexState | null;
  const base = stored ?? emptyState(row.authorId, row.status as RIndexState['status']);
  // The column holds a code; rows from before codes hold free text, read as a source failure.
  const errorCode = row.error ? ((ERROR_CODES as readonly string[]).includes(row.error) ? (row.error as RIndexErrorCode) : 'source') : null;
  return {
    ...base,
    authorId: row.authorId,
    status: row.status as RIndexState['status'],
    r: row.r,
    h: row.h ?? base.h,
    progress: { done: row.progressDone, total: row.progressTotal },
    computedAt: row.computedAt ? row.computedAt.toISOString() : null,
    error: null,
    errorCode,
  };
}

/** A queued row waiting for the OpenAlex reset: never stale until its time comes. */
function waitingUntilOf(row: Row): number | null {
  const at = (row.state as RIndexState | null)?.waitingUntil;
  const ms = at ? Date.parse(at) : NaN;
  return Number.isFinite(ms) ? ms : null;
}

/** The stored r-index of a researcher, finished or in progress, or `null` if the site has never measured them. */
export async function readRIndex(authorAddress: string): Promise<RIndexState | null> {
  const id = shortId(authorAddress);
  if (!id?.startsWith('A')) return null;
  const row = await prisma.researchAuthorMetric.findUnique({ where: { authorId: id } });
  return row ? asState(row) : null;
}

export type StartResult =
  | { ok: true; state: RIndexState; started: boolean; waiting?: boolean }
  | { ok: false; reason: 'not-found' | 'busy' };

/**
 * Start (or join) a measurement. Returns the stored state when it is fresh, running or waiting, so a second reader
 * never starts a second run. When the OpenAlex credit gate would not leave enough for the run, the run is queued for
 * after the daily reset (`waiting: true`, the handler answers 202). `enqueue` hands the author id to the job queue and
 * resolves false when there is no queue (local development without a database worker), in which case the run happens
 * in this process, or, when it must wait, on the first request after its time.
 */
export async function startRIndex(authorAddress: string, now: Date, enqueue: EnqueueRIndex): Promise<StartResult> {
  const id = shortId(authorAddress);
  if (!id?.startsWith('A')) return { ok: false, reason: 'not-found' };
  const existing = await prisma.researchAuthorMetric.findUnique({ where: { authorId: id } });
  if (existing) {
    const age = now.getTime() - (existing.computedAt?.getTime() ?? 0);
    const metric = (existing.state as RIndexState | null)?.metric;
    if (existing.status === 'done' && age < FRESH_DAYS * DAY && metric === 'r2') return { ok: true, state: asState(existing), started: false };
    const waitingUntil = waitingUntilOf(existing);
    if (existing.status === 'queued' && waitingUntil != null && waitingUntil > now.getTime()) {
      return { ok: true, state: asState(existing), started: false, waiting: true };
    }
    const moving = existing.status === 'queued' || existing.status === 'running';
    if (moving && waitingUntil == null && now.getTime() - existing.updatedAt.getTime() < STALE_RUN_MS) {
      return { ok: true, state: asState(existing), started: false };
    }
  }
  const startedToday = await prisma.researchAuthorMetric.count({
    where: { requestedAt: { gte: new Date(now.getTime() - DAY) } },
  });
  if (startedToday >= DAILY_STARTS) return { ok: false, reason: 'busy' };

  const researcher = await getResearcher(id);
  if (!researcher) return { ok: false, reason: 'not-found' };
  const admit = admitJobStart(await budgetSnapshot(), estimateRIndex(researcher.works, true), now.getTime());
  const waitingAt = admit.ok ? null : waitingStart(admit.until || nextMidnightUtc(now.getTime()), id);
  // A re-measure keeps the last answer on screen (r, state) until the new one lands; a waiting run says when it starts.
  const previous = (existing?.state ?? null) as RIndexState | null;
  const waitingState: RIndexState | null = waitingAt
    ? { ...(previous ?? emptyState(id, 'queued')), status: 'queued', waitingUntil: waitingAt.toISOString(), error: null, errorCode: null }
    : null;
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
  const withWait = waitingState ? { ...fields, state: waitingState as unknown as Prisma.InputJsonValue } : fields;
  const row = await prisma.researchAuthorMetric.upsert({
    where: { authorId: id },
    create: { authorId: id, ...withWait },
    update: withWait,
  });
  if (waitingAt) {
    // Without a queue the waiting row is all there is: the first request after its time starts it.
    await enqueue(id, { startAfter: waitingAt });
    return { ok: true, state: asState(row), started: true, waiting: true };
  }
  const queued = await enqueue(id);
  if (!queued) void runRIndex(id, now.getUTCFullYear(), { enqueue });
  return { ok: true, state: asState(row), started: true };
}

export interface RunOptions {
  signal?: AbortSignal | undefined;
  /** Queues the run again after the OpenAlex reset when the credit gate closes mid-run. */
  enqueue?: EnqueueRIndex | undefined;
}

/**
 * Do one measurement and store it: what the job runs. Never throws; a failure is stored on the row as a code. When
 * the credit gate closes mid-run, the progress is kept and the run is queued for after the reset; the papers already
 * measured come back from their cache. A run refused again after one such wait fails with code 'allowance'.
 */
export async function runRIndex(authorId: string, year: number, opts: RunOptions = {}): Promise<void> {
  const { signal } = opts;
  const startedAt = Date.now();
  let lastWrite = 0;
  let last: RIndexState | null = null;
  let resumed = false;
  try {
    const before = await prisma.researchAuthorMetric.findUnique({ where: { authorId }, select: { state: true } });
    const prior = (before?.state ?? null) as RIndexState | null;
    resumed = !!prior?.waitingUntil;
    await prisma.researchAuthorMetric.update({
      where: { authorId },
      data: {
        status: 'running',
        ...(prior ? { state: { ...prior, waitingUntil: null } as unknown as Prisma.InputJsonValue } : {}),
      },
    });
    const done = await measureResearcher(authorId, {
      year,
      signal,
      onProgress: async (s) => {
        last = s;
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
    const refused = err instanceof SourceError && err.kind === 'budget';
    if (refused && !resumed) {
      // Keep the progress and wait for the reset; the papers measured so far are cached.
      const at = waitingStart(err.until ?? nextMidnightUtc(Date.now()), authorId);
      const progress: RIndexState = last ?? emptyState(authorId, 'queued');
      await orFallback(
        prisma.researchAuthorMetric.update({
          where: { authorId },
          data: {
            status: 'queued',
            r: progress.r,
            progressDone: progress.progress.done,
            progressTotal: progress.progress.total,
            state: { ...progress, status: 'queued', waitingUntil: at.toISOString() } as unknown as Prisma.InputJsonValue,
            error: null,
          },
        }),
        null,
        { source: 'rmh-research:r-index-store' },
      );
      if (opts.enqueue) await opts.enqueue(authorId, { startAfter: at });
      return;
    }
    const aborted = signal?.aborted === true;
    const code: RIndexErrorCode = refused
      ? 'allowance'
      : aborted
        ? Date.now() - startedAt >= RUN_EXPIRE_MS - 5_000
          ? 'timeout'
          : 'stopped'
        : 'source';
    console.error(`[rmh-research] r-index for ${authorId} failed: ${code} (${err instanceof Error ? err.name : 'error'})`);
    await orFallback(
      prisma.researchAuthorMetric.update({ where: { authorId }, data: { status: 'failed', error: code } }),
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

/**
 * The finished r-index of some researchers, by OpenAlex id: what the search page shows beside a name the site has
 * measured. One indexed read of at most 50 ids; an id with no finished measurement is simply absent.
 */
export async function measuredR(ids: readonly string[]): Promise<Map<string, number>> {
  const wanted = [...new Set(ids.filter((id) => /^A\d{2,12}$/.test(id)))].slice(0, 50);
  if (!wanted.length) return new Map();
  const rows = await prisma.researchAuthorMetric.findMany({
    where: { authorId: { in: wanted }, status: 'done' },
    select: { authorId: true, r: true },
    take: 50,
  });
  return new Map(rows.map((row) => [row.authorId, row.r]));
}
