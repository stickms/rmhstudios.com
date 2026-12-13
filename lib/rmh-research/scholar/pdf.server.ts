/**
 * Open-access PDFs for the site's own reader. pdf.js runs same-origin and the CSP does not let the browser fetch a
 * publisher's host, so the server fetches a paper's PDF once, keeps it in object storage and serves it from there
 * (`../api/research.pdf.server.ts`).
 *
 * Not an open proxy. A caller names a paper (`W…` or `pmid:…`), never a URL, and the only URLs ever fetched are the
 * ones `pdfCandidates` in `openalex.server.ts` lists for that paper: copies under a licence that lets the site keep
 * and serve them. A paper with free copies but none of those (and a paper only PubMed knows, which gives no licence)
 * is answered `licence`, with the copy at its host to link to. Each fetch goes through `safeFetch`, which refuses
 * private addresses on every hop.
 *
 * What is stored is bounded two ways, because both routes are open to visitors without an account. A copy is kept for
 * `PDF_RETENTION_MS` (30 days): the jobs worker's daily `research.pdf-prune` cron (`../pdf-prune-jobs.server.ts`)
 * deletes older ones with `pruneStoredPdfs`, and a paper opened after that is fetched again. And the whole site starts
 * at most `SITE_FETCHES_PER_HOUR` new fetches an hour, counted in Redis across processes (per process when Redis is
 * not configured); past that a paper is answered as unreachable for now, and that answer is not remembered.
 */
import { cached, lruL1 } from '@/lib/cached.server';
import { discardStream } from '@/lib/http-body.server';
import { CpuGateFullError, createCpuGate } from '@/lib/images/cpu-gate.server';
import { validatePdfBuffer } from '@/lib/library/upload-validation';
import { checkRateLimit, withRateLimitAsync } from '@/lib/rate-limit.server';
import { readBytesCapped, safeFetch, SsrfError } from '@/lib/ssrf-guard.server';
import { deleteObject, getObject, getObjectSize, listObjectEntries, putObject } from '@/lib/storage/s3.server';
import type { PdfUnavailableReason } from '../pdf.contract';
import { europePmcArticleUrl, pdfCandidates, USER_AGENT, type PdfCandidates } from './openalex.server';
import { fullWork } from './service.server';

/** The largest PDF the reader takes. Scanned theses run to tens of megabytes; past this it is a book, not a paper. */
export const MAX_PDF_BYTES = 50 * 1024 * 1024;
/** One source, redirects and body included. */
const CANDIDATE_TIMEOUT_MS = 20_000;
/**
 * Every source together, counted from when the paper's turn at the gate comes. The reader is waiting on the answer
 * and a proxy in front gives up at about 100 s: the index lookup (about 12 s at most for a `W…` id; a PMID takes two,
 * and OpenAlex's 429s and 5xx answers are retried), the wait for a turn (`MAX_QUEUE_WAIT_MS`) and this stay under that
 * together in all but the slowest cases.
 */
const TOTAL_DEADLINE_MS = 45_000;
/** A paper that waited longer than this for a turn is answered as unreachable for now rather than fetched. */
const MAX_QUEUE_WAIT_MS = 30_000;
/** A source is not started with less time than this left: it could not finish. */
const MIN_ATTEMPT_MS = 2_000;
/** How long a paper that had no readable PDF is not tried again. Its sources rarely change faster. */
const FAILURE_TTL_MS = 6 * 3_600_000;
/**
 * How long a paper whose sources failed for a passing reason (a host that hung, refused or said 5xx, or our own
 * deadline) is not tried again. Short, so a host that comes back is asked again soon; long enough that a popular paper
 * on a dead host does not spend a fetch slot and the site's hourly budget on every open.
 */
const HOST_RETRY_MS = 10 * 60_000;
const SIZE_TTL_MS = 6 * 3_600_000;

/** The folder every stored copy and the note of its source live in. */
const PDF_PREFIX = 'rmh-research/pdf/';
/** How long a stored copy is kept. The daily prune deletes older ones; a reader after that fetches the paper again. */
const PDF_RETENTION_MS = 30 * 24 * 3_600_000;

/**
 * The fetch budget per address, shared by the prepare route and by the file route when it has to fetch: a fetch is
 * up to six outbound requests and 50 MB, so it is limited like a write. Reading a stored copy is not charged here.
 */
const PDF_FETCH_RATE_LIMIT = {
  policy: 'write',
  // 3 an hour before `RATE_LIMIT_MULTIPLIER` (4 by default, so 12): a fifth of the site's hourly budget, so one
  // address cannot spend it all. A copy already stored is read without being charged.
  limit: 3,
  windowMs: 3_600_000,
  prefix: 'research-pdf',
} as const;

/**
 * New fetches the whole site starts in an hour, whoever asks. It bounds storage: a paper is two objects (the PDF and
 * the note of its source) kept 30 days, so at most 60 × 24 × 30 × 2 = 86,400 objects exist at once, which one daily
 * prune lists whole (`PRUNE_LIST_LIMIT`) and deletes a day of (`PRUNE_DELETE_LIMIT`). Raising it past about 69 an
 * hour leaves keys the prune never reaches. Not multiplied by `RATE_LIMIT_MULTIPLIER`: it is a ceiling on storage
 * and outbound traffic, not a courtesy limit per visitor.
 */
const SITE_FETCHES_PER_HOUR = 60;

/**
 * At most four papers are fetched at once per process, and at most sixteen wait for a turn. Each fetch holds up to
 * `MAX_PDF_BYTES` until it is stored (briefly twice that while the chunks are joined), so this is what bounds the
 * memory a burst of new papers can take. A full queue is answered as unreachable for now and is not remembered.
 */
const fetchGate = createCpuGate(4, 16);

/**
 * Stored sizes, per process on purpose: a stored object is never rewritten while it is kept, and pdf.js asks for a
 * few hundred ranges of one paper, each of which would otherwise cost a HEAD to storage before its read. Only papers
 * that are stored are kept, so a paper stored by another process is found on its next request. A copy the prune
 * deleted is noticed by the file route when its read finds nothing, which forgets the size and fetches the paper again.
 */
const storedSizes = lruL1('research-pdf-size', { maxEntries: 5000 });

export type EnsurePdfResult =
  | { ok: true; key: string; bytes: number; host: string | null }
  /** `hostUrl`: a free copy at its host, for the reader to link to (`PdfCandidates.hostUrl`). */
  | { ok: false; reason: PdfUnavailableReason; landingUrl: string | null; hostUrl: string | null };

/**
 * A failure that says nothing lasting about the paper. `busy`: the index was down, the queue was full or the site's
 * hourly budget was spent, so no source was asked; answered but not remembered. `host`: a source failed for a passing
 * reason or was not asked in time; remembered for `HOST_RETRY_MS` only. Other failures are remembered for
 * `FAILURE_TTL_MS`.
 */
type Attempt = EnsurePdfResult & { transient?: 'busy' | 'host' };

/**
 * One source's answer. `transient` marks a failure that says nothing lasting about the paper (DNS, a refused or reset
 * connection, a timeout, the shared deadline, a 5xx, 408 or 429), so the next request asks again.
 */
type CandidateResult = { bytes: Buffer } | { reason: CandidateFailure; transient: boolean };

/** The ways one source can fail. `none` and `licence` are decided before any source is asked. */
type CandidateFailure = Extract<PdfUnavailableReason, 'unreachable' | 'not-pdf' | 'too-large'>;

/** `W123` or `pmid:123` in their canonical spelling, or null for anything else. */
export function normalizePdfId(raw: string): string | null {
  const s = raw.trim();
  const work = /^w(\d{2,12})$/i.exec(s);
  if (work?.[1]) return `W${work[1]}`;
  const pmid = /^pmid:(\d{1,9})$/i.exec(s);
  if (pmid?.[1]) return `pmid:${pmid[1]}`;
  return null;
}

/** `W123` stays `W123`; `pmid:123` becomes `pmid-123`. Only letters, digits and a hyphen, so safe in a key and a filename. */
function fileStem(id: string): string {
  return id.replace(':', '-');
}

/** Where a paper's PDF is stored. `id` must be normalised (`normalizePdfId`). */
export function pdfStorageKey(id: string): string {
  return `${PDF_PREFIX}${fileStem(id)}.pdf`;
}

/** Where the host a stored PDF came from is kept, beside it. */
function pdfMetaKey(id: string): string {
  return `${PDF_PREFIX}${fileStem(id)}.json`;
}

/** The name a saved copy gets in the reader's browser. */
export function pdfFilename(id: string): string {
  return `${fileStem(id)}.pdf`;
}

/** The size of a paper's stored PDF, or null when none is stored. `id` must be normalised. */
export async function storedPdfSize(id: string): Promise<number | null> {
  const key = pdfStorageKey(id);
  const known = storedSizes.get<number>(key);
  if (known !== undefined) return known;
  const size = await getObjectSize(key);
  if (size === null || size <= 0) return null;
  storedSizes.set(key, size, SIZE_TTL_MS);
  return size;
}

/** Forget a stored size, when the object turned out to be gone. */
export function forgetStoredPdf(id: string): void {
  storedSizes.delete(pdfStorageKey(id));
}

/**
 * Charge this address's fetch budget, just before a paper that is not stored is fetched: the 429 to answer when it is
 * spent, or null to go on. Both PDF routes call it only after finding no stored copy, so reading one is never charged.
 */
export function chargePdfFetch(request: Request): Promise<Response | null> {
  const { policy, ...limit } = PDF_FETCH_RATE_LIMIT;
  return withRateLimitAsync(request, policy, limit);
}

async function storedHost(id: string): Promise<string | null> {
  try {
    const meta = await getObject(pdfMetaKey(id));
    if (!meta) return null;
    const parsed = JSON.parse(meta.body.toString('utf8')) as { host?: unknown };
    return typeof parsed.host === 'string' ? parsed.host : null;
  } catch {
    // The record of where it came from is a nicety; the PDF is served without it.
    return null;
  }
}

/**
 * Make a paper's PDF ready to serve. A stored copy answers at once; otherwise the paper's candidate URLs are tried in
 * order until one gives a PDF, which is stored. Concurrent calls for one paper share one fetch (`cached` runs one
 * loader per key per process), and a paper whose sources all gave a lasting answer without a readable PDF is answered
 * from memory for six hours.
 */
export async function ensurePdf(rawId: string): Promise<EnsurePdfResult> {
  const id = normalizePdfId(rawId);
  if (!id) return { ok: false, reason: 'none', landingUrl: null, hostUrl: null };
  const key = pdfStorageKey(id);
  const size = await storedPdfSize(id);
  if (size !== null) return { ok: true, key, bytes: size, host: await storedHost(id) };

  const attempt = await cached<Attempt>(`rr:pdf:attempt:${id}`, FAILURE_TTL_MS, () => fetchAndStore(id, key), {
    // A success is in storage, which the next call reads first; a busy answer is not about the paper.
    shouldCache: (value) => {
      const a = value as Attempt;
      return !a.ok && a.transient !== 'busy';
    },
    ttlFor: (value) => ((value as Attempt).transient === 'host' ? HOST_RETRY_MS : FAILURE_TTL_MS),
  });
  if (attempt.ok) return { ok: true, key: attempt.key, bytes: attempt.bytes, host: attempt.host };
  return { ok: false, reason: attempt.reason, landingUrl: attempt.landingUrl, hostUrl: attempt.hostUrl };
}

/**
 * Whether opening this paper may start a fetch, so a route charges the fetch budget (`chargePdfFetch`) only then.
 * False when a copy is stored or when the sources list no copy the site may keep, since the answer (`none` or
 * `licence`) is then given without asking any host. A lookup that fails counts as true: charging is the safe side.
 */
export async function pdfFetchNeeded(rawId: string): Promise<boolean> {
  const id = normalizePdfId(rawId);
  if (!id || (await storedPdfSize(id)) !== null) return false;
  try {
    const found = await candidatesFor(id);
    return !!found && found.urls.length > 0;
  } catch {
    return true;
  }
}

/** The candidate URLs for a paper: OpenAlex's for a `W…` id, and for a PMID the work OpenAlex files it under. */
async function candidatesFor(id: string): Promise<PdfCandidates | null> {
  if (id.startsWith('W')) return pdfCandidates(id);
  const work = await fullWork(id);
  if (!work) return null;
  if (/^W\d+$/.test(work.id)) {
    const listed = await pdfCandidates(work.id);
    if (listed) return listed;
  }
  // Only PubMed knows this paper. PubMed gives no licence, so its PMC copy is never kept here: the reader links to it.
  return { urls: [], landingUrl: work.locations.landingUrl, hostUrl: europePmcArticleUrl(work.ids.pmcid) };
}

/** True while the site has new fetches left this hour. Shared through Redis; per process without it. */
async function siteFetchBudgetLeft(): Promise<boolean> {
  const result = await checkRateLimit('site', {
    limit: SITE_FETCHES_PER_HOUR,
    windowMs: 3_600_000,
    prefix: 'research-pdf-site',
    applyMultiplier: false,
  });
  return result.allowed;
}

async function fetchAndStore(id: string, key: string): Promise<Attempt> {
  let found: PdfCandidates | null;
  try {
    found = await candidatesFor(id);
  } catch {
    // The index was down or slow. Nothing is known about the paper, so this is not remembered.
    return { ok: false, reason: 'unreachable', landingUrl: null, hostUrl: null, transient: 'busy' };
  }
  if (!found) return { ok: false, reason: 'none', landingUrl: null, hostUrl: null };
  if (found.urls.length === 0) {
    // No copy the site may keep. A free one at its host is linked to instead (`licence`); with none, there is none.
    const reason = found.hostUrl ? 'licence' : 'none';
    return { ok: false, reason, landingUrl: found.landingUrl, hostUrl: found.hostUrl };
  }
  const target = found;
  const notNow: Attempt = {
    ok: false,
    reason: 'unreachable',
    landingUrl: target.landingUrl,
    hostUrl: target.hostUrl,
    transient: 'busy',
  };
  const queued = Date.now();
  try {
    return await fetchGate.run(async () => {
      // The reader has already waited long enough that the sources' time would not fit before the proxy gives up.
      if (Date.now() - queued > MAX_QUEUE_WAIT_MS) return notNow;
      // Charged here, once the turn has come, so only a fetch that really starts counts against the hour.
      if (!(await siteFetchBudgetLeft())) return notNow;
      // The deadline starts now: time spent on the index and in the queue is not taken from the sources.
      return fetchFirstPdf(id, key, target, Date.now() + TOTAL_DEADLINE_MS);
    });
  } catch (err) {
    if (err instanceof CpuGateFullError) return notNow;
    throw err;
  }
}

/** Which failure to report when every source failed: the one that says most about the paper itself. */
const TELLING: Record<CandidateFailure, number> = { unreachable: 0, 'not-pdf': 1, 'too-large': 2 };

async function fetchFirstPdf(id: string, key: string, target: PdfCandidates, deadline: number): Promise<Attempt> {
  // One signal for the whole run: safeFetch's own timeout restarts on every redirect hop, this one does not.
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), Math.max(0, deadline - Date.now()));
  let reason: CandidateFailure = 'unreachable';
  // Whether every source was asked and gave an answer about the paper. Only then is the failure remembered for long.
  let lasting = true;
  try {
    for (const url of target.urls) {
      const left = deadline - Date.now();
      if (left < MIN_ATTEMPT_MS) {
        // The sources left were never asked, so one of them may still have the PDF.
        lasting = false;
        break;
      }
      const got = await fetchCandidate(url, Math.min(CANDIDATE_TIMEOUT_MS, left), controller.signal);
      if ('bytes' in got) {
        const host = hostOf(url);
        await putObject(key, got.bytes, 'application/pdf');
        storedSizes.set(key, got.bytes.length, SIZE_TTL_MS);
        await writeMeta(id, host, url);
        return { ok: true, key, bytes: got.bytes.length, host };
      }
      // A source cut off by the shared deadline counts as transient however it failed.
      if (got.transient || controller.signal.aborted) lasting = false;
      if (TELLING[got.reason] > TELLING[reason]) reason = got.reason;
    }
  } finally {
    clearTimeout(timer);
  }
  const failed: Attempt = { ok: false, reason, landingUrl: target.landingUrl, hostUrl: target.hostUrl };
  return lasting ? failed : { ...failed, transient: 'host' };
}

const FETCH_HEADERS = {
  'User-Agent': USER_AGENT,
  Accept: 'application/pdf,*/*;q=0.5',
  // PDFs are compressed inside already; identity also keeps the byte cap about the bytes on the wire.
  'Accept-Encoding': 'identity',
} as const;

/**
 * A refusal by `safeFetch` that will be the same next time: a private address, a non-https hop, too many redirects.
 * Its DNS failures are `SsrfError`s too, but a name that did not resolve may resolve in a minute.
 */
function refusedForGood(err: unknown): boolean {
  return err instanceof SsrfError && !/\bDNS\b/.test(err.message);
}

/** An error status that is about the moment, not the paper: the server failed, timed out or asked us to slow down. */
function transientStatus(status: number): boolean {
  return status >= 500 || status === 408 || status === 425 || status === 429;
}

async function fetchCandidate(url: string, timeoutMs: number, signal: AbortSignal): Promise<CandidateResult> {
  let res: Response;
  try {
    res = await safeFetch(url, { headers: FETCH_HEADERS, timeoutMs, maxRedirects: 5, signal });
  } catch (err) {
    // An SsrfError (a private address or a non-https hop), DNS, TLS, a refused connection or the deadline: the
    // source could not be read, and the next one is tried.
    return { reason: 'unreachable', transient: !refusedForGood(err) };
  }
  if (!res.ok) {
    await discardStream(res.body);
    // A 4xx (not found, gone, forbidden) is the source's answer about this paper; a 5xx, 408 or 429 is not.
    return { reason: 'unreachable', transient: transientStatus(res.status) };
  }
  if (/^\s*text\/html\b/i.test(res.headers.get('content-type') ?? '')) {
    // A landing page, a sign-in or a bot check. Not read: the magic bytes would say the same after the whole page.
    await discardStream(res.body);
    return { reason: 'not-pdf', transient: false };
  }
  let bytes: Buffer | null;
  try {
    bytes = await readBytesCapped(res, MAX_PDF_BYTES, { signal });
  } catch {
    // The deadline passed or the source broke off mid-body.
    return { reason: 'unreachable', transient: true };
  }
  if (!bytes) return { reason: 'too-large', transient: false };
  // The bytes decide, never the declared type: `%PDF-` in the first kilobyte, and not a compressed container.
  if (!validatePdfBuffer(bytes).ok) return { reason: 'not-pdf', transient: false };
  return { bytes };
}

function hostOf(url: string): string | null {
  try {
    return new URL(url).hostname.replace(/^www\./, '') || null;
  } catch {
    return null;
  }
}

async function writeMeta(id: string, host: string | null, source: string): Promise<void> {
  try {
    const meta = { host, source, fetchedAt: new Date().toISOString() };
    await putObject(pdfMetaKey(id), Buffer.from(JSON.stringify(meta)), 'application/json');
  } catch {
    // The PDF is stored; only the note of where it came from is missing, and the reader shows no host for it.
  }
}

/** Objects one prune lists, at most. Storage lists a thousand keys a request. */
const PRUNE_LIST_LIMIT = 100_000;
/** Objects one prune deletes, at most: more than the hourly cap can add in a day (a PDF and its note per paper). */
const PRUNE_DELETE_LIMIT = 30_000;
/** Deletes in flight at once. */
const PRUNE_CONCURRENCY = 8;

export interface PdfPruneSummary {
  listed: number;
  /** Objects past the retention age, deleted or not. */
  expired: number;
  deleted: number;
  failed: number;
  /** The listing reached `PRUNE_LIST_LIMIT`: keys past it were not looked at this run. */
  capped: boolean;
}

/**
 * Delete the stored copies, and their notes, that storage last wrote more than `PDF_RETENTION_MS` ago, oldest first
 * and at most `PRUNE_DELETE_LIMIT` a run. Deleting is safe at any time: a paper whose copy is gone is fetched again
 * when it is next opened. An entry storage gave no time for is kept. A listing that reaches its bound sees the keys
 * that sort first; the ones after it are reached as those age out.
 */
export async function pruneStoredPdfs(now: number = Date.now()): Promise<PdfPruneSummary> {
  const entries = await listObjectEntries(PDF_PREFIX, PRUNE_LIST_LIMIT);
  const expired: { key: string; at: number }[] = [];
  for (const entry of entries) {
    const at = entry.lastModified?.getTime();
    if (!entry.key.startsWith(PDF_PREFIX) || at === undefined || Number.isNaN(at)) continue;
    if (now - at > PDF_RETENTION_MS) expired.push({ key: entry.key, at });
  }
  expired.sort((a, b) => a.at - b.at);
  const targets = expired.slice(0, PRUNE_DELETE_LIMIT);
  let deleted = 0;
  let failed = 0;
  for (let i = 0; i < targets.length; i += PRUNE_CONCURRENCY) {
    const batch = targets.slice(i, i + PRUNE_CONCURRENCY);
    const results = await Promise.allSettled(batch.map((t) => deleteObject(t.key)));
    for (const r of results) {
      if (r.status === 'fulfilled') deleted++;
      else failed++;
    }
  }
  return { listed: entries.length, expired: expired.length, deleted, failed, capped: entries.length >= PRUNE_LIST_LIMIT };
}
