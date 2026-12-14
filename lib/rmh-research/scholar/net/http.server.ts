/**
 * The one door every RMH Research source goes out through. `sourceFetch` names the site in the User-Agent (never a
 * reader, never an email address or a key), waits for the source's pacing slot and lease, times out, classifies the
 * answer into a small set of failure kinds and keeps each source's health.
 *
 * Global `fetch` on purpose (not `safeFetch`): every host here is fixed in code, never user-supplied, and the API
 * cache-policy probe stubs global fetch. Nothing else in the research modules calls `fetch` (the PDF fetcher, which
 * goes to hosts named by OpenAlex, keeps its own guarded path).
 */
import { USER_AGENT } from './user-agent';
import type { SourceId } from '../sources';
import { classifyOpenAlex429, isBudgetRefusal, isShapeRefusal, readRateHeaders } from './budget-policy';
import { recordFailure, recordOk, restingUntil, type FailureKind } from './health.server';
import { PaceBusyError, paceRule, takeSlot } from './pace.server';

export { USER_AGENT } from './user-agent';
export type { FailureKind } from './health.server';

export class SourceError extends Error {
  constructor(
    readonly source: SourceId,
    /** HTTP status, 0 when no request was sent or it timed out. */
    readonly status: number,
    readonly kind: FailureKind,
    message?: string,
    /** Epoch ms when asking again is worth it. */
    readonly until: number | null = null,
  ) {
    super(message ?? `${source} ${kind}${status ? ` ${status}` : ''}`);
    this.name = 'SourceError';
  }
}

export interface SourceFetchOptions {
  source: SourceId;
  /** Pacing pool inside a source: 'list' | 'single' for Crossref, 'job' for r-index OpenAlex calls. */
  pool?: string | undefined;
  timeoutMs: number;
  maxWaitMs: number;
  /** Retries on 5xx and on 429s that are not budget refusals. Page paths 1, fills 1, jobs 3. */
  retries?: number | undefined;
  signal?: AbortSignal | undefined;
  accept?: 'json' | 'xml' | 'text' | undefined;
  /** POST with a form body (Wikidata's query service). GET when absent. */
  form?: Record<string, string> | undefined;
  /** Per-source error shapes, such as Europe PMC's errCode inside a 200. */
  classify?: ((status: number, body: string, headers: Headers) => FailureKind | null) | undefined;
  onResponse?: ((status: number, headers: Headers, body: string) => void | Promise<void>) | undefined;
}

export interface SourceResponse {
  status: number;
  body: string;
  headers: Headers;
}

const ACCEPT: Record<NonNullable<SourceFetchOptions['accept']>, string> = {
  json: 'application/json',
  xml: 'application/atom+xml, application/xml;q=0.9, text/xml;q=0.8',
  text: 'text/plain, */*;q=0.5',
};

/** The URL as it may appear in a log or an error: never with a key in it. */
export function loggableUrl(url: string | URL): string {
  try {
    const u = new URL(String(url));
    u.searchParams.delete('api_key');
    return u.toString();
  } catch {
    return '[unparseable url]';
  }
}

/** Wait before a retry. A cancelled request stops waiting at once; the next attempt then sees the aborted signal. */
function pause(ms: number, signal?: AbortSignal): Promise<void> {
  return new Promise((resolve) => {
    if (signal?.aborted) return resolve();
    const timer = setTimeout(resolve, ms);
    signal?.addEventListener(
      'abort',
      () => {
        clearTimeout(timer);
        resolve();
      },
      { once: true },
    );
  });
}

function isAbort(err: unknown): boolean {
  return err instanceof Error && (err.name === 'AbortError' || err.name === 'TimeoutError');
}

/** One request, its body read in full. Throws on a network error or a timeout. */
async function fetchOnce(url: string | URL, opts: SourceFetchOptions): Promise<SourceResponse> {
  const signals = [AbortSignal.timeout(opts.timeoutMs)];
  if (opts.signal) signals.push(opts.signal);
  const headers: Record<string, string> = { 'user-agent': USER_AGENT, accept: ACCEPT[opts.accept ?? 'json'] };
  const init: RequestInit = { headers, signal: AbortSignal.any(signals) };
  if (opts.form) {
    init.method = 'POST';
    headers['content-type'] = 'application/x-www-form-urlencoded';
    init.body = new URLSearchParams(opts.form).toString();
  }
  const res = await fetch(url, init);
  return { status: res.status, headers: res.headers, body: await res.text() };
}

/**
 * Fetch from a source. Resolves with the response on 2xx, null on 404, and throws `SourceError` for every other
 * outcome: a resting source and a full pace are refused without a request.
 */
export async function sourceFetch(url: string | URL, opts: SourceFetchOptions): Promise<SourceResponse | null> {
  const { source } = opts;
  const shown = loggableUrl(url);
  const resting = await restingUntil(source);
  if (resting) throw new SourceError(source, 0, 'cooling', `${source} is resting after failures`, resting);
  const key = opts.pool ? `${source}:${opts.pool}` : source;
  // A job waits out a longer Retry-After than a page, which has a reader waiting.
  const retryAfterCapMs = opts.pool === 'job' ? 8_000 : 2_000;
  const retries = opts.retries ?? 1;
  // A background job's failures (an r-index count timing out on a broad filter) say little about the source's health
  // for readers, and must not rest it for every page: only reader-facing calls count toward the breaker.
  const fail = (kind: FailureKind, retryAfterMs?: number) => (opts.pool === 'job' ? Promise.resolve() : recordFailure(source, kind, retryAfterMs));

  for (let attempt = 0; ; attempt++) {
    let release: () => Promise<void>;
    try {
      release = await takeSlot(key, { maxWaitMs: opts.maxWaitMs, signal: opts.signal });
    } catch (err) {
      if (err instanceof PaceBusyError) {
        throw new SourceError(source, 0, 'busy', `${source} pacing is full`, Date.now() + paceRule(key).gapMs);
      }
      throw new SourceError(source, 0, 'timeout', `${source} wait was cancelled`);
    }

    const got = await fetchOnce(url, opts).catch((err: unknown) => ({ failed: err }));
    await release();
    if ('failed' in got) {
      const cancelled = opts.signal?.aborted === true;
      const kind: FailureKind = isAbort(got.failed) ? 'timeout' : 'down';
      if (!cancelled) await fail(kind);
      if (kind === 'down' && attempt < retries && !cancelled) {
        await pause(400 * 2 ** attempt, opts.signal);
        continue;
      }
      throw new SourceError(source, 0, kind, `${source} ${kind} at ${shown}`);
    }
    const { status, headers, body } = got;
    await opts.onResponse?.(status, headers, body);

    const custom = opts.classify?.(status, body, headers) ?? null;
    if (custom) {
      await fail(custom);
      throw new SourceError(source, status, custom, `${source} ${status} ${custom} at ${shown}`);
    }
    if (status >= 200 && status < 300) {
      await recordOk(source);
      return { status, body, headers };
    }
    if (status === 404) return null;
    if (status === 400 || status === 422) {
      throw new SourceError(source, status, 'bad-request', `${source} ${status} at ${shown}: ${body.slice(0, 160)}`);
    }
    if (status === 429) {
      const h = readRateHeaders(headers);
      if (source === 'openalex' && isBudgetRefusal(status, h, body)) {
        throw new SourceError(source, status, 'budget', `${source} daily budget used`, null);
      }
      // OpenAlex refusing this request's shape (a wide OR list, a broad boolean) is a bad request, not overload.
      if (source === 'openalex' && isShapeRefusal(body)) {
        throw new SourceError(source, status, 'bad-request', `${source} 429 (${classifyOpenAlex429(body)}) at ${shown}`);
      }
      const retryAfterMs = h.retryAfterSec != null && h.retryAfterSec >= 0 ? h.retryAfterSec * 1000 : null;
      if (attempt < retries && retryAfterMs != null && retryAfterMs <= retryAfterCapMs) {
        await pause(Math.max(retryAfterMs, 250), opts.signal);
        continue;
      }
      await fail('rate-limit', retryAfterMs ?? undefined);
      const why = source === 'openalex' ? ` (${classifyOpenAlex429(body)})` : '';
      const until = Date.now() + (retryAfterMs ?? (source === 'arxiv' ? 60_000 : 5_000));
      throw new SourceError(source, status, 'rate-limit', `${source} 429${why} at ${shown}`, until);
    }
    if (status >= 500) {
      await fail('down');
      if (attempt < retries) {
        await pause(400 * 2 ** attempt, opts.signal);
        continue;
      }
      throw new SourceError(source, status, 'down', `${source} ${status} at ${shown}`);
    }
    // Any other status (401, 403, 410…) says the request will not work as sent.
    throw new SourceError(source, status, 'bad-request', `${source} ${status} at ${shown}`);
  }
}

/** `sourceFetch` and parse the JSON body. Null on 404; a body that is not JSON is the source being down. */
export async function sourceJson<T>(url: string | URL, opts: SourceFetchOptions): Promise<T | null> {
  const res = await sourceFetch(url, { ...opts, accept: opts.accept ?? 'json' });
  if (!res) return null;
  try {
    return JSON.parse(res.body) as T;
  } catch {
    throw new SourceError(opts.source, res.status, 'down', `${opts.source} answered with a body that is not JSON`);
  }
}
