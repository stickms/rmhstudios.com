/**
 * Enrichment: the OpenAlex row behind each candidate the other indexes returned, so a joined row carries OpenAlex's
 * id, citation count, field, authors with their ids, and open copies. Usually one paid call a page: one
 * `filter=doi:a|b|…` batch for up to 100 DOIs (1 credit).
 *
 * Rows are cached by key (`rr:row:v1:<key>`, a DOI, PMID or W id) for 7 days, and a key OpenAlex does not know is
 * cached as a miss for a day. Only keys that were asked and answered are written: a batch cut off by the time box
 * writes nothing for the keys it did not answer (which is why this is not `cachedMany`, which would store every key a
 * cut-off loader left out as a miss). A batch that lands after the time box still writes what it found, so the next
 * pass of the same search uses it.
 *
 * A paid batch already running for the same keys is joined, not asked again: in this process through a map, and
 * across processes through a short Redis marker (`rr:enrich:fly:<hash>`), whose holder writes the rows the others then
 * read from the row cache. Two readers sending the same new query, or a pass that comes while the last pass's batch is
 * still out, pay once.
 */
import { createHash } from 'node:crypto';
import { CACHE_PROCESS_ID, peekL1, putL1 } from '@/lib/cached.server';
import { redisCacheMGet, redisSetJSON, redisStateDelIfValue, redisStateSetNx } from '@/lib/redis.server';
import { rowSingle, rowsByDoi, rowsByIds, rowsByPmid } from '../openalex.server';
import { SourceError } from '../net/http.server';
import { Inflight } from '../net/inflight';
import type { BudgetLevel } from '../sources';
import type { WorkSummary } from '../types';
import { keyValue, workIdOf, type Candidate } from './candidate';

const ROW_TTL_MS = 7 * 24 * 3_600_000;
const MISS_TTL_MS = 24 * 3_600_000;
/** A DOI batch is worth its credit from this many misses; fewer go as free singles. */
const BATCH_FROM = 4;
/** DOIs asked in a batch but absent from its answer, then asked singly (OpenAlex merges preprints into articles). */
const ABSENT_SINGLES = 5;
/** PMIDs or W ids asked singly before a batch is worth it. */
const ID_SINGLES = 3;
/** Free singles when the enrich lane is closed. */
const REFUSED_SINGLES = 10;
const REFUSED_BOX_MS = 2_000;
/** How long another process's batch marker holds: a batch times out well inside it. */
const FLY_TTL_MS = 15_000;
const FLY_POLL_MS = 250;

type Cached = WorkSummary | { miss: true };

export interface EnrichResult {
  /** Rows by candidate key ('doi:…', 'pmid:…', 'W…'). */
  rows: Map<string, WorkSummary>;
  paidCalls: number;
  /** True when the enrich lane was closed and only free singles ran. */
  limited: boolean;
}

const rowKey = (key: string) => `rr:row:v1:${key}`;

/** Read rows from the row cache: a row, null for a cached miss, or absent when the key was never answered. */
export async function readRows(keys: readonly string[]): Promise<Map<string, WorkSummary | null>> {
  const out = new Map<string, WorkSummary | null>();
  const remote: string[] = [];
  for (const k of keys) {
    const local = peekL1<Cached>(rowKey(k));
    if (local === undefined) remote.push(k);
    else out.set(k, 'miss' in local ? null : local);
  }
  if (remote.length) {
    const values = await redisCacheMGet<Cached>(remote.map(rowKey));
    remote.forEach((k, i) => {
      const v = values[i];
      if (v === undefined || v === null) return;
      const isMiss = typeof v === 'object' && 'miss' in v;
      putL1(rowKey(k), v, isMiss ? MISS_TTL_MS : ROW_TTL_MS);
      out.set(k, isMiss ? null : (v as WorkSummary));
    });
  }
  return out;
}

/** Write one answered key: a row, or null for "OpenAlex does not know it". */
export function writeRow(key: string, row: WorkSummary | null): void {
  const value: Cached = row ?? { miss: true };
  const ttl = row ? ROW_TTL_MS : MISS_TTL_MS;
  putL1(rowKey(key), value, ttl);
  void redisSetJSON(rowKey(key), value, ttl);
}

/** Paid batches running in this process, by the kind and sorted ids they ask. */
const flying = new Inflight<Promise<Map<string, WorkSummary>>>();
let flySeq = 0;

/** What joining a batch gave: the batch's own answer, or 'elsewhere' when another process holds it. */
type Shared = { kind: 'own' | 'joined'; found: Promise<Map<string, WorkSummary>> } | { kind: 'elsewhere' };

/**
 * Run a paid batch once for a set of ids: join the one this process is already running for the same set, step aside
 * when another process holds its marker, or run it.
 */
async function shareBatch(kind: string, ids: readonly string[], run: () => Promise<Map<string, WorkSummary>>): Promise<Shared> {
  const hash = createHash('sha1').update(`${kind}:${[...ids].sort().join('|')}`).digest('hex');
  const here = flying.get(hash);
  if (here) return { kind: 'joined', found: here };
  const marker = `rr:enrich:fly:${hash}`;
  flySeq = (flySeq + 1) % Number.MAX_SAFE_INTEGER;
  const token = `${CACHE_PROCESS_ID}:enrich:${flySeq}`;
  // Checked again after the await: a concurrent caller in this process may have started the batch meanwhile.
  const claimed = await redisStateSetNx(marker, token, FLY_TTL_MS);
  const raced = flying.get(hash);
  if (raced) {
    if (claimed) void redisStateDelIfValue(marker, token);
    return { kind: 'joined', found: raced };
  }
  if (claimed === false) return { kind: 'elsewhere' };
  const found: Promise<Map<string, WorkSummary>> = run().finally(() => {
    flying.settle(hash, found);
    if (claimed) void redisStateDelIfValue(marker, token);
  });
  flying.start(hash, found);
  return { kind: 'own', found };
}

/** Rows another process's batch writes to the row cache, read until every key is answered (the caller time-boxes). */
async function rowsLanding(keys: readonly string[], until: number): Promise<Map<string, WorkSummary | null>> {
  for (;;) {
    const got = await readRows(keys);
    if (got.size >= keys.length || Date.now() + FLY_POLL_MS > until) return got;
    await new Promise((resolve) => setTimeout(resolve, FLY_POLL_MS));
  }
}

function isClosedLane(err: unknown): boolean {
  return err instanceof SourceError && err.source === 'openalex' && err.kind === 'budget';
}

function timeBox<T>(p: Promise<T>, ms: number): Promise<T | undefined> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => resolve(undefined), ms);
    p.then(
      (v) => {
        clearTimeout(timer);
        resolve(v);
      },
      (e: unknown) => {
        clearTimeout(timer);
        reject(e instanceof Error ? e : new Error(String(e)));
      },
    );
  });
}

/** The keys a candidate list needs rows for, most relevant first: DOIs (and version DOIs), PMIDs and W ids. */
export function enrichKeys(cands: readonly Candidate[]): { dois: string[]; pmids: string[]; works: string[] } {
  const dois: string[] = [];
  const pmids: string[] = [];
  const works: string[] = [];
  const push = (list: string[], v: string | null) => {
    if (v && !list.includes(v)) list.push(v);
  };
  for (const c of cands) {
    const own = c.keys.filter((k) => k.startsWith('doi:')).map((k) => k.slice(4));
    for (const d of own) push(dois, d);
    for (const l of c.links) if (l.startsWith('doi:')) push(dois, l.slice(4));
    if (own.length === 0) {
      push(pmids, keyValue(c, 'pmid'));
      if (c.source === 'openalex-titles') push(works, workIdOf(c));
    }
  }
  return { dois, pmids, works };
}

/**
 * Rows for candidates, from the row cache and OpenAlex. `allowPaid: false` keeps to free singles (the joined list sets
 * it once a request has spent its share of paid batches), as when the enrich lane is closed.
 */
export async function enrich(
  cands: readonly Candidate[],
  opts: { level: BudgetLevel; signal?: AbortSignal | undefined; timeBoxMs: number; allowPaid?: boolean | undefined },
): Promise<EnrichResult> {
  const allowPaid = opts.allowPaid !== false;
  const until = Date.now() + opts.timeBoxMs;
  const rows = new Map<string, WorkSummary>();
  const { dois, pmids, works } = enrichKeys(cands);
  const all = [...dois.map((d) => `doi:${d}`), ...pmids.map((p) => `pmid:${p}`), ...works];
  const cached = await readRows(all);
  for (const [k, row] of cached) if (row) rows.set(k, row);
  const missing = (list: string[], prefix: string) => list.filter((v) => !cached.has(`${prefix}${v}`));
  const doiMiss = missing(dois, 'doi:');
  const pmidMiss = missing(pmids, 'pmid:');
  const workMiss = missing(works, '');
  let paidCalls = 0;
  let limited = false;

  const answer = (key: string, row: WorkSummary | null) => {
    writeRow(key, row);
    if (row) rows.set(key, row);
  };
  const single = async (key: string): Promise<void> => {
    const row = await rowSingle(key, opts.signal);
    answer(key, row);
  };
  const singles = async (keys: readonly string[]) => {
    await Promise.all(keys.map((k) => single(k).catch((err: unknown) => {
      if (isClosedLane(err)) limited = true;
    })));
  };

  // DOIs that cannot sit in a `|` list go singly, as do all of them when there are too few for a batch.
  const batchable = doiMiss.filter((d) => !/[,|]/.test(d));
  const awkward = doiMiss.filter((d) => /[,|]/.test(d));
  const tasks: Promise<unknown>[] = [singles(awkward.map((d) => `doi:${d}`))];

  const refusedKeys: string[] = [];
  /** A batch another process is running: take its rows from the row cache as they land. */
  const fromElsewhere = (keys: string[]) =>
    rowsLanding(keys, until).then((got) => {
      for (const [k, row] of got) if (row) rows.set(k, row);
    });
  if (batchable.length >= BATCH_FROM && !allowPaid) {
    refusedKeys.push(...batchable.map((d) => `doi:${d}`));
  } else if (batchable.length >= BATCH_FROM) {
    const batch = shareBatch('doi', batchable, () => rowsByDoi(batchable, undefined)).then(async (shared) => {
      if (shared.kind === 'elsewhere') return fromElsewhere(batchable.map((d) => `doi:${d}`));
      if (shared.kind === 'own') paidCalls += Math.ceil(batchable.length / 100);
      const found = await shared.found;
      // A joined batch's owner writes its rows and asks its absent DOIs; this caller only reads the answer.
      if (shared.kind === 'joined') {
        for (const d of batchable) {
          const row = found.get(d);
          if (row) rows.set(`doi:${d}`, row);
        }
        return;
      }
      const absent: string[] = [];
      for (const d of batchable) {
        const row = found.get(d);
        if (row) answer(`doi:${d}`, row);
        else absent.push(d);
      }
      const asked = absent.slice(0, ABSENT_SINGLES);
      for (const d of absent.slice(ABSENT_SINGLES)) answer(`doi:${d}`, null);
      await singles(asked.map((d) => `doi:${d}`));
    });
    tasks.push(
      batch.catch((err: unknown) => {
        if (!isClosedLane(err)) return;
        limited = true;
        refusedKeys.push(...batchable.map((d) => `doi:${d}`));
      }),
    );
  } else {
    tasks.push(singles(batchable.map((d) => `doi:${d}`)));
  }

  const idTask = (list: string[], prefix: string, batchFn: (ids: string[]) => Promise<Map<string, WorkSummary>>) => {
    if (list.length === 0) return;
    if (list.length <= ID_SINGLES) {
      tasks.push(singles(list.map((v) => `${prefix}${v}`)));
      return;
    }
    if (!allowPaid) {
      refusedKeys.push(...list.map((v) => `${prefix}${v}`));
      return;
    }
    tasks.push(
      shareBatch(prefix || 'W', list, () => batchFn(list))
        .then(async (shared) => {
          if (shared.kind === 'elsewhere') return fromElsewhere(list.map((v) => `${prefix}${v}`));
          if (shared.kind === 'own') paidCalls += 1;
          const found = await shared.found;
          for (const v of list) {
            const row = found.get(v) ?? null;
            if (shared.kind === 'own') answer(`${prefix}${v}`, row);
            else if (row) rows.set(`${prefix}${v}`, row);
          }
        })
        .catch((err: unknown) => {
          if (!isClosedLane(err)) return;
          limited = true;
          refusedKeys.push(...list.map((v) => `${prefix}${v}`));
        }),
    );
  };
  idTask(pmidMiss, 'pmid:', (ids) => rowsByPmid(ids));
  idTask(workMiss, '', (ids) => rowsByIds(ids));

  await timeBox(Promise.all(tasks), opts.timeBoxMs);

  // The enrich lane was closed: a few free singles, most relevant first, within a short box.
  if (refusedKeys.length) {
    const order = new Map(all.map((k, i) => [k, i]));
    const first = [...new Set(refusedKeys)].sort((a, b) => (order.get(a) ?? 0) - (order.get(b) ?? 0)).slice(0, REFUSED_SINGLES);
    await timeBox(singles(first), REFUSED_BOX_MS);
  }
  return { rows, paidCalls: limited ? 0 : paidCalls, limited: limited || (!allowPaid && refusedKeys.length > 0) };
}
