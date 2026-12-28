/**
 * `orFallback` — "use this value if the call fails", without hiding WHY it failed.
 *
 * Route loaders and fire-and-forget fetches used to write `.catch(() => null)`. That turns an expected "not found"
 * and a real outage into the same `null`: the page renders its empty state and nobody hears about the 500.
 *
 * `orFallback(work, fallback, { source })` keeps the same shape (the fallback is still returned, so the page never
 * throws) but tells the two apart:
 *  - a failure whose HTTP status is in `expect` (default 401/403/404/410, the "legitimately absent" family) is silent;
 *  - anything else, a 5xx, a network error, a timeout, a thrown bug, is reported once, tagged with `source`:
 *    in the browser through `reportClientError` (rate-limited, de-duplicated), on the server as one
 *    `[settle:<source>]` log line.
 *
 * Client-safe: no database, no `node:*`. The reporter is loaded lazily so a server render never pulls the browser
 * beacon module in.
 *
 * `lib/__tests__/swallowed-catch-ratchet.test.ts` stops new `.catch(() => null)` sites from appearing.
 */

/** Statuses that mean "there is nothing here for you", not "something broke". */
export const ABSENT_STATUSES: readonly number[] = [401, 403, 404, 410];

export interface OrFallbackOptions {
  /** Where the call lives, e.g. `'route:library'`. Shown in the report; keep it short and stable. */
  source: string;
  /** Statuses to treat as expected (silent). Defaults to {@link ABSENT_STATUSES}. */
  expect?: readonly number[];
}

/** The HTTP status carried by `HttpError` (`.status`) and `AppError` (`.status` getter), if any. */
function statusOf(error: unknown): number | undefined {
  if (typeof error !== 'object' || error === null) return undefined;
  const status = (error as { status?: unknown }).status;
  return typeof status === 'number' ? status : undefined;
}

/** Is this failure one the caller said to expect? Exported for tests. */
export function isExpectedFailure(error: unknown, expect: readonly number[] = ABSENT_STATUSES): boolean {
  const status = statusOf(error);
  return status !== undefined && expect.includes(status);
}

function report(error: unknown, source: string): void {
  try {
    if (typeof window === 'undefined') {
      const message = error instanceof Error ? error.message : String(error);
      console.warn(`[settle:${source}] ${message.slice(0, 300)}`);
      return;
    }
    void import('@/lib/client-errors').then((m) => m.reportClientError(error, { source: `settle:${source}` }));
  } catch {
    // Reporting must never be the thing that throws.
  }
}

/**
 * Await `work` (a promise, or a function returning one so a synchronous throw is caught too) and return its value, or
 * `fallback` if it fails. Unexpected failures are reported; see the file comment.
 */
export async function orFallback<T, F>(
  work: Promise<T> | (() => Promise<T>),
  fallback: F,
  options: OrFallbackOptions,
): Promise<T | F> {
  try {
    return await (typeof work === 'function' ? work() : work);
  } catch (error) {
    if (!isExpectedFailure(error, options.expect)) report(error, options.source);
    return fallback;
  }
}

/**
 * Resolve `p`, but if it hasn't settled within `ms` resolve `fallback` instead.
 * Never rejects — a rejection from `p` also yields `fallback`. The timer is
 * cleared once `p` settles so a resolved promise can't leak a pending timeout.
 */
export function withTimeout<T>(p: Promise<T>, ms: number, fallback: T): Promise<T> {
  return new Promise<T>((resolve) => {
    const timer = setTimeout(() => resolve(fallback), ms);
    p.then(
      (value) => {
        clearTimeout(timer);
        resolve(value);
      },
      () => {
        clearTimeout(timer);
        resolve(fallback);
      },
    );
  });
}
