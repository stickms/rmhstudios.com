/** Sign in with RMH Studios as a game does it: the browser part with a cookie jar, the rest with the token the game gets. */
import { createHash, randomBytes } from 'node:crypto';
import { expect } from 'vitest';
import { unpackOAuthQuery } from '@/lib/auth/oauth-query';
import { BASE_URL, type Client, type JsonBody } from './client';

export const CALLBACK = 'http://127.0.0.1:51234/callback';
export const CLIENT = { client_id: 'industrial-messiah' };

export const form = (path: string, fields: Record<string, string>) =>
  fetch(`${BASE_URL}${path}`, { method: 'POST', body: new URLSearchParams(fields) });

export function authorize(over: Record<string, string> = {}) {
  const verifier = randomBytes(32).toString('base64url');
  const state = randomBytes(8).toString('hex');
  const query = new URLSearchParams({
    ...CLIENT,
    response_type: 'code',
    redirect_uri: CALLBACK,
    scope: 'openid profile offline_access worlds',
    state,
    code_challenge: createHash('sha256').update(verifier).digest('base64url'),
    code_challenge_method: 'S256',
    ...over,
  });
  return { verifier, state, path: `/api/auth/oauth2/authorize?${query}` };
}

/** Follows redirects inside the site, as a browser would, up to a page or the game's own address. */
export async function browse(client: Client, path: string): Promise<URL> {
  let at = new URL(path, BASE_URL);
  for (let hop = 0; hop < 6; hop++) {
    if (at.origin !== new URL(BASE_URL).origin || !/^\/(api\/auth\/oauth2|oauth\/(sign-in|ask))/.test(at.pathname))
      return at;
    const res = await client.get(at.pathname + at.search, { accept: 'text/html' });
    // The provider redirects a browser that navigates, and tells a script (which `fetch` says it is) where to go.
    const next: string | null = res.headers.get('location') ?? res.body?.url ?? null;
    if (!next) throw new Error(`${at.pathname} answered ${res.status} ${JSON.stringify(res.body).slice(0, 300)}`);
    at = new URL(next, at);
  }
  throw new Error('went in circles');
}

export interface Tokens {
  access_token: string;
  refresh_token: string;
  id_token?: string;
}

export async function signInGame(client: Client): Promise<Tokens> {
  const { verifier, state, path } = authorize();
  let at = await browse(client, path);
  if (at.pathname === '/oauth/consent') {
    const res = await client.post('/api/auth/oauth2/consent', {
      accept: true,
      oauth_query: unpackOAuthQuery(at.searchParams.get('q') ?? undefined),
    });
    expect(res.status, JSON.stringify(res.body)).toBe(200);
    at = new URL(res.body.url);
  }
  expect(at.origin + at.pathname).toBe(CALLBACK);
  expect(at.searchParams.get('state')).toBe(state);
  const res = await form('/api/auth/oauth2/token', {
    ...CLIENT,
    grant_type: 'authorization_code',
    code: at.searchParams.get('code') ?? '',
    redirect_uri: CALLBACK,
    code_verifier: verifier,
  });
  const body = (await res.json()) as Tokens;
  expect(res.status, JSON.stringify(body)).toBe(200);
  return body;
}

/** The game: a token and no cookies. `at`: the part of the API it talks to. */
export function game(token: string, at = '/api/worlds') {
  const call = async (method: string, path: string, body?: unknown): Promise<{ status: number; body: JsonBody }> => {
    const raw = body instanceof Uint8Array;
    const res = await fetch(`${BASE_URL}${at}${path}`, {
      method,
      headers: {
        authorization: `Bearer ${token}`,
        ...(body === undefined ? {} : { 'content-type': raw ? 'application/octet-stream' : 'application/json' }),
      },
      ...(body === undefined ? {} : { body: raw ? new Uint8Array(body) : JSON.stringify(body) }),
    });
    const bytes = Buffer.from(await res.arrayBuffer());
    const json = res.headers.get('content-type')?.includes('json');
    return { status: res.status, body: json ? JSON.parse(bytes.toString()) : bytes };
  };
  const join = (what: Record<string, unknown>) =>
    call('POST', '/join', { game: 'industrial-messiah', version: '0.6.0', build: 'b1', format: 3, ...what });
  return { call, join };
}
