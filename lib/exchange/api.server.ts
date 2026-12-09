/**
 * The wrapper every `/api/v1/exchange/*` route goes through (spec "TypeScript edge").
 *
 * Unlike the rest of `/api/v1`, these routes take three kinds of caller:
 *   - a `DeveloperApiKey` (Authorization: Bearer / X-API-Key): the full `withDeveloperApi` path, with its scope,
 *     tier limit, daily quota, test-mode fixtures and Idempotency-Key replay;
 *   - the site session (the trading screen): per-member limits and the site's own idempotency table;
 *   - nobody, for market data only, at a low per-address limit.
 * A key always wins over a cookie, so a bot's scopes cannot be widened by a browser session riding along.
 *
 * On top of whatever the caller's path applies, each route has the exchange's own per-second limit: market data
 * and account reads 20/s, orders 10/s with bursts of 20 (20 per 2 s window).
 *
 * The member the exchange acts for is the authenticated one and nothing else; see `client.server.ts`.
 */
import { randomBytes } from 'node:crypto';
import { auth } from '@/lib/auth';
import { hasSessionCookie } from '@/lib/session-cookie';
import { orFallback } from '@/lib/errors/settle';
import { CORS_HEADERS } from '@/lib/api/developer-auth.server';
import { withDeveloperApi } from '@/lib/api/with-developer-api.server';
import { hasScope } from '@/lib/api/scopes';
import { rateLimitAddress } from '@/lib/api/ip-allowlist';
import { isCrossSiteCookieMutation } from '@/lib/api/cross-site';
import { peekTextBodyLimited, RequestBodyTooLargeError } from '@/lib/http-body.server';
import { DEFAULT_JSON_LIMIT } from '@/lib/request-limits';
import { errorBody, defaultStatus } from '@/lib/api/errors';
import { checkRateLimit, getClientIp } from '@/lib/rate-limit.server';
import { claimIdempotency, hashBody, recordIdempotency, releaseIdempotency } from '@/lib/api/idempotency.server';
import { ExchangeUnavailableError, rmxRequest, type RmxCall } from '@/lib/exchange/client.server';
import type { z } from 'zod';

export type ExchangeAccess = 'market' | 'account' | 'trade';

export const EXCHANGE_SCOPES: Record<ExchangeAccess, string> = {
  market: 'read:market',
  account: 'read:account',
  trade: 'trade:orders',
};

const LIMITS: Record<ExchangeAccess | 'anonymous', { limit: number; windowMs: number }> = {
  market: { limit: 20, windowMs: 1_000 },
  account: { limit: 20, windowMs: 1_000 },
  trade: { limit: 20, windowMs: 2_000 },
  /** Signed-out market data, per address. */
  anonymous: { limit: 10, windowMs: 5_000 },
};

export interface ExchangeCtx {
  /** The authenticated member; null only on anonymous market-data calls. */
  userId: string | null;
  /**
   * Whether this caller may place orders: a key with `trade:orders`, or the member's own session (the trading
   * screen). Gates the stream token's `colo` claim, so a read-only key cannot mint order entry.
   */
  canTrade: boolean;
  request: Request;
  params: Record<string, string>;
  json: (data: unknown, status?: number) => Response;
  error: (code: string, message: string, status?: number, extra?: Record<string, string>) => Response;
  noContent: () => Response;
}

type Handler = (ctx: ExchangeCtx) => Promise<Response>;
type RouteArgs = { request: Request; params?: Record<string, string> };

function hasApiKey(request: Request): boolean {
  return /^bearer\s/i.test(request.headers.get('authorization') ?? '') || request.headers.has('x-api-key');
}

function responder(requestId: string, headers: Record<string, string> = {}) {
  const base = { 'Content-Type': 'application/json', 'X-Request-Id': requestId, ...CORS_HEADERS, ...headers };
  return {
    json: (data: unknown, status = 200) => new Response(JSON.stringify(data), { status, headers: base }),
    error: (code: string, message: string, status?: number, extra?: Record<string, string>) =>
      new Response(JSON.stringify(errorBody(code, message, requestId)), {
        status: status ?? defaultStatus(code),
        headers: { ...base, ...extra },
      }),
    noContent: () => new Response(null, { status: 204, headers: { ...base, 'Content-Type': '' } }),
  };
}

async function exchangeLimit(bucket: ExchangeAccess | 'anonymous', access: ExchangeAccess, identity: string) {
  return checkRateLimit(identity, { ...LIMITS[bucket], prefix: `exchange-${access}`, applyMultiplier: false });
}

/** Runs the handler, turning an unreachable exchange into 503 `exchange_unavailable`. */
async function run(handler: Handler, ctx: ExchangeCtx): Promise<Response> {
  try {
    return await handler(ctx);
  } catch (err) {
    if (err instanceof ExchangeUnavailableError) {
      console.warn(`[exchange] ${err.message}`);
      return ctx.error('exchange_unavailable', 'The exchange is unavailable. Try again shortly.', 503, {
        'Retry-After': '5',
      });
    }
    throw err;
  }
}

export function exchangeHandler(access: ExchangeAccess, handler: Handler, opts: { idempotent?: boolean } = {}) {
  return async ({ request, params = {} }: RouteArgs): Promise<Response> => {
    if (hasApiKey(request)) {
      return withDeveloperApi(
        request,
        async (c) => {
          const rl = await exchangeLimit(access, access, `key:${c.keyId}`);
          if (!rl.allowed)
            return c.error('rate_limited', 'Too many exchange requests. Slow down.', 429, {
              'Retry-After': String(rl.retryAfter),
            });
          return run(handler, {
            userId: c.userId,
            canTrade: hasScope(c.scopes, EXCHANGE_SCOPES.trade),
            request,
            params,
            json: c.json,
            error: c.error,
            noContent: c.noContent,
          });
        },
        { scope: EXCHANGE_SCOPES[access], idempotent: opts.idempotent },
      );
    }
    return viaSession(access, handler, request, params, Boolean(opts.idempotent));
  };
}

async function viaSession(
  access: ExchangeAccess,
  handler: Handler,
  request: Request,
  params: Record<string, string>,
  idempotent: boolean,
): Promise<Response> {
  const res = responder(`req_${randomBytes(12).toString('hex')}`);
  let userId: string | null = null;
  try {
    // An order from another *.rmhstudios.com page would carry the member's cookie (SameSite is per site) and needs
    // no preflight as text/plain: the cookie is believed on a write only from the site's own pages.
    if (isCrossSiteCookieMutation(request)) {
      return res.error('forbidden', 'Cross-site requests cannot use your session.', 403);
    }
    // The handlers read their own body; bound it first (a clone, read as a stream) so a chunked upload is cut off.
    let bodyText = '';
    if (request.method !== 'GET' && request.method !== 'HEAD') {
      try {
        bodyText = await peekTextBodyLimited(request, DEFAULT_JSON_LIMIT);
      } catch (err) {
        if (err instanceof RequestBodyTooLargeError) {
          return res.error('payload_too_large', `Request body is larger than ${DEFAULT_JSON_LIMIT} bytes.`, 413);
        }
      }
    }
    if (hasSessionCookie(request.headers)) {
      const session = await orFallback(auth.api.getSession({ headers: request.headers }), null, {
        source: 'exchange:session',
      });
      userId = session?.user?.id ?? null;
    }
    if (!userId && access !== 'market') return res.error('missing_key', 'Sign in or send an API key.', 401);

    const rl = userId
      ? await exchangeLimit(access, access, `user:${userId}`)
      : await exchangeLimit('anonymous', access, `ip:${rateLimitAddress(getClientIp(request))}`);
    if (!rl.allowed)
      return res.error('rate_limited', 'Too many exchange requests. Slow down.', 429, {
        'Retry-After': String(rl.retryAfter),
      });

    const idemKey = idempotent && userId ? request.headers.get('idempotency-key')?.trim() : null;
    const canTrade = userId !== null;
    if (!idemKey || !userId) return await run(handler, { userId, canTrade, request, params, ...res });
    return await withSiteIdempotency(userId, idemKey, request, bodyText, res, () =>
      run(handler, { userId, canTrade, request, params, ...res }),
    );
  } catch (err) {
    console.error('[exchange] handler error:', err);
    return res.error('internal_error', 'Something went wrong handling the request.', 500);
  }
}

/** The site's Idempotency-Key replay (`lib/api/idempotency.server.ts`), as `defineHandler` uses it. */
async function withSiteIdempotency(
  userId: string,
  key: string,
  request: Request,
  bodyText: string,
  res: ReturnType<typeof responder>,
  act: () => Promise<Response>,
): Promise<Response> {
  const path = new URL(request.url).pathname;
  const claim = await claimIdempotency(userId, key, request.method, path, hashBody(bodyText));
  if (claim.kind === 'invalid')
    return res.error('invalid_request', 'Idempotency-Key must be at most 255 characters.', 400);
  if (claim.kind === 'conflict')
    return res.error(
      'idempotency_conflict',
      'This Idempotency-Key was already used with a different request body.',
      409,
    );
  if (claim.kind === 'in-flight')
    return res.error('idempotency_conflict', 'This request is already being processed.', 409, { 'Retry-After': '1' });
  if (claim.kind === 'replay')
    return new Response(claim.body, {
      status: claim.status,
      headers: { 'Content-Type': 'application/json', 'Idempotency-Replayed': 'true', ...CORS_HEADERS },
    });
  let response: Response;
  try {
    response = await act();
  } catch (err) {
    await releaseIdempotency(userId, key);
    throw err;
  }
  await recordIdempotency(userId, key, response.status, await response.clone().text());
  return response;
}

/**
 * Forward one call to rmx-server as the context's member and answer with its result: the contract-checked body on
 * success, rmx-server's own error code and status on a 4xx (spec "Errors").
 */
export async function forward<S extends z.ZodType>(
  ctx: ExchangeCtx,
  call: Omit<RmxCall, 'userId'>,
  schema: S | null,
  map?: (data: z.infer<S>) => unknown | Promise<unknown>,
): Promise<Response> {
  const r = await rmxRequest({ ...call, userId: ctx.userId }, schema);
  if (!r.ok) return ctx.error(r.code, r.message, r.status);
  if (r.status === 204 || r.data === null) return ctx.noContent();
  return ctx.json(map ? await map(r.data) : r.data, r.status);
}
