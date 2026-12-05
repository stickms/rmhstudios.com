/**
 * Typed upstream client for rmx-server (spec "Architecture" / "Internal HTTP API").
 *
 * Every call carries `X-RMX-Internal: RMX_INTERNAL_SECRET` and, when a member is known, `X-RMX-Account: <userId>`.
 * The headers are built here from scratch: nothing from the caller's request (its cookies, its own
 * `X-RMX-Account`) is ever copied upstream, so the account rmx-server acts on is always the one the edge
 * authenticated.
 */
import type { z } from 'zod';
import { upstreamError } from '@/lib/exchange/contracts';

const DEFAULT_URL = 'http://exchange:7020';
/** Short: a member waiting on a dead engine should see "offline" fast, and a request never hangs. */
const TIMEOUT_MS = 2_500;

/** rmx-server could not be reached, timed out, is not configured, or answered 5xx. Routes answer 503. */
export class ExchangeUnavailableError extends Error {
  constructor(reason: string) {
    super(`exchange unavailable: ${reason}`);
    this.name = 'ExchangeUnavailableError';
  }
}

export function rmxSecret(): string {
  return process.env.RMX_INTERNAL_SECRET ?? '';
}

export interface RmxCall {
  method: 'GET' | 'POST' | 'DELETE';
  /** Internal path, e.g. `/v1/markets/PEAR/book`. */
  path: string;
  query?: Record<string, string | number | undefined>;
  body?: unknown;
  /** The authenticated member, or null for anonymous market data. */
  userId: string | null;
}

export type RmxResult<T> =
  | { ok: true; status: number; data: T }
  /** rmx-server refused the request with its own error code (4xx). */
  | { ok: false; status: number; code: string; message: string };

export async function rmxRequest<S extends z.ZodType>(call: RmxCall, schema: S | null): Promise<RmxResult<z.infer<S>>> {
  const secret = rmxSecret();
  if (!secret) throw new ExchangeUnavailableError('RMX_INTERNAL_SECRET is not set');

  const url = new URL(call.path, process.env.RMX_URL || DEFAULT_URL);
  for (const [k, v] of Object.entries(call.query ?? {})) if (v !== undefined) url.searchParams.set(k, String(v));

  const headers: Record<string, string> = { 'X-RMX-Internal': secret, Accept: 'application/json' };
  if (call.userId) headers['X-RMX-Account'] = call.userId;
  if (call.body !== undefined) headers['Content-Type'] = 'application/json';

  let res: Response;
  try {
    res = await fetch(url, {
      method: call.method,
      headers,
      body: call.body === undefined ? null : JSON.stringify(call.body),
      signal: AbortSignal.timeout(TIMEOUT_MS),
      redirect: 'error',
    });
  } catch (err) {
    throw new ExchangeUnavailableError((err as Error)?.name ?? 'fetch failed');
  }
  if (res.status >= 500) throw new ExchangeUnavailableError(`upstream ${res.status}`);

  const text = await res.text();
  let json: unknown = null;
  try {
    json = text ? JSON.parse(text) : null;
  } catch {
    throw new ExchangeUnavailableError('upstream sent non-JSON');
  }

  if (!res.ok) {
    const e = upstreamError.safeParse(json);
    return e.success
      ? { ok: false, status: res.status, code: e.data.error.code, message: e.data.error.message ?? e.data.error.code }
      : { ok: false, status: res.status, code: 'invalid_request', message: 'The exchange refused the request.' };
  }
  if (schema === null || res.status === 204) return { ok: true, status: res.status, data: null as z.infer<S> };
  const parsed = schema.safeParse(json);
  if (!parsed.success) {
    console.error(`[exchange] ${call.method} ${call.path}: response does not match the contract`, parsed.error.issues[0]);
    throw new ExchangeUnavailableError('upstream response does not match the contract');
  }
  return { ok: true, status: res.status, data: parsed.data };
}
