import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { resetHealthForTests, restingUntil } from '../net/health.server';
import { loggableUrl, SourceError, sourceFetch, USER_AGENT } from '../net/http.server';
import { resetPaceForTests } from '../net/pace.server';
import { fixtureText } from './fixture';

const URL_ = 'https://www.ebi.ac.uk/europepmc/webservices/rest/search?query=x';
const opts = { source: 'europepmc' as const, timeoutMs: 2_000, maxWaitMs: 2_000 };

function respond(...answers: (Response | Error)[]) {
  const fetchMock = vi.fn(async () => {
    const next = answers.length > 1 ? answers.shift()! : answers[0]!;
    if (next instanceof Error) throw next;
    return next.clone();
  });
  vi.stubGlobal('fetch', fetchMock);
  return fetchMock;
}

beforeEach(() => {
  resetHealthForTests();
  resetPaceForTests();
});
afterEach(() => {
  vi.unstubAllGlobals();
});

describe('sourceFetch', () => {
  it('sends the site User-Agent and nothing personal', async () => {
    const f = respond(new Response('{}', { status: 200 }));
    await sourceFetch(URL_, opts);
    const init = (f.mock.calls[0] as unknown as [string, RequestInit])[1];
    const headers = init.headers as Record<string, string>;
    expect(USER_AGENT).toBe('rmhstudios-research/1.0 (+https://rmhstudios.com/rmh-research)');
    expect(headers['user-agent']).toBe(USER_AGENT);
    expect(Object.keys(headers).sort()).toEqual(['accept', 'user-agent']);
  });
  it('answers null on 404', async () => {
    respond(new Response('not found', { status: 404 }));
    await expect(sourceFetch(URL_, opts)).resolves.toBeNull();
  });
  it('does not retry a 400', async () => {
    const f = respond(new Response('bad', { status: 400 }));
    await expect(sourceFetch(URL_, { ...opts, retries: 1 })).rejects.toMatchObject({ kind: 'bad-request', status: 400 });
    expect(f).toHaveBeenCalledTimes(1);
  });
  it('waits out a short Retry-After and tries again', async () => {
    const f = respond(new Response('', { status: 429, headers: { 'retry-after': '0' } }), new Response('{"ok":1}', { status: 200 }));
    const res = await sourceFetch(URL_, { ...opts, retries: 1 });
    expect(res?.body).toBe('{"ok":1}');
    expect(f).toHaveBeenCalledTimes(2);
  });
  it('never retries an OpenAlex daily_budget refusal', async () => {
    const body = fixtureText('openalex/error-429-daily-budget.json');
    const f = respond(new Response(body, { status: 429, headers: { 'retry-after': '1', 'x-ratelimit-remaining': '0' } }));
    const err = await sourceFetch('https://api.openalex.org/works?filter=doi:10.1/x', { source: 'openalex', timeoutMs: 2_000, maxWaitMs: 2_000, retries: 3 }).catch((e: unknown) => e);
    expect(err).toBeInstanceOf(SourceError);
    expect((err as SourceError).kind).toBe('budget');
    expect(f).toHaveBeenCalledTimes(1);
  });
  it('retries a 5xx once, then reports the source down', async () => {
    const f = respond(new Response('', { status: 503 }));
    await expect(sourceFetch(URL_, { ...opts, retries: 1 })).rejects.toMatchObject({ kind: 'down', status: 503 });
    expect(f).toHaveBeenCalledTimes(2);
  });
  it('times out', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(
        (_url: string, init: RequestInit) =>
          new Promise((_resolve, reject) => init.signal?.addEventListener('abort', () => reject(init.signal?.reason as Error))),
      ),
    );
    await expect(sourceFetch(URL_, { ...opts, timeoutMs: 50, retries: 0 })).rejects.toMatchObject({ kind: 'timeout' });
  });
  it('keeps api_key out of logged URLs', () => {
    expect(loggableUrl('https://api.openalex.org/works?filter=x&api_key=secret')).not.toContain('secret');
  });
});

describe('health', () => {
  it('rests a source after three failures in a minute, and refuses without a request', async () => {
    const f = respond(new Error('network'));
    for (let i = 0; i < 2; i++) await sourceFetch(URL_, { ...opts, retries: 0 }).catch(() => undefined);
    expect(await restingUntil('europepmc')).toBeNull();
    await sourceFetch(URL_, { ...opts, retries: 0 }).catch(() => undefined);
    expect(await restingUntil('europepmc')).not.toBeNull();
    const calls = f.mock.calls.length;
    await expect(sourceFetch(URL_, opts)).rejects.toMatchObject({ kind: 'cooling' });
    expect(f.mock.calls.length).toBe(calls);
  });
  it('does not count bad requests or budget refusals', async () => {
    respond(new Response('bad', { status: 400 }));
    for (let i = 0; i < 4; i++) await sourceFetch(URL_, { ...opts, retries: 0 }).catch(() => undefined);
    expect(await restingUntil('europepmc')).toBeNull();
  });
  it('treats an OpenAlex request-shape 429 as a bad request that never rests OpenAlex', async () => {
    respond(new Response(JSON.stringify({ error: 'Too Many Requests', reason: 'wide_or_filter' }), { status: 429 }));
    const url = 'https://api.openalex.org/works?filter=cites:W1|W2';
    for (let i = 0; i < 4; i++) {
      await expect(sourceFetch(url, { source: 'openalex', timeoutMs: 2_000, maxWaitMs: 2_000, retries: 0 })).rejects.toMatchObject({ kind: 'bad-request' });
    }
    expect(await restingUntil('openalex')).toBeNull();
  });
  it('does not let background job failures rest a source for readers', async () => {
    respond(new Response('', { status: 503 }));
    const url = 'https://api.openalex.org/autocomplete/works?filter=cites:W1';
    for (let i = 0; i < 4; i++) {
      await sourceFetch(url, { source: 'openalex', pool: 'job', timeoutMs: 2_000, maxWaitMs: 2_000, retries: 0 }).catch(() => undefined);
      resetPaceForTests();
    }
    expect(await restingUntil('openalex')).toBeNull();
  });
  it('rests arXiv for 90 seconds', async () => {
    respond(new Error('network'));
    const before = Date.now();
    for (let i = 0; i < 3; i++) {
      await sourceFetch('https://export.arxiv.org/api/query?search_query=all:x', { source: 'arxiv', timeoutMs: 1_000, maxWaitMs: 10_000, retries: 0 }).catch(() => undefined);
      resetPaceForTests();
    }
    const until = await restingUntil('arxiv');
    expect(until).not.toBeNull();
    expect(until! - before).toBeGreaterThanOrEqual(89_000);
  });
});

describe('NCBI answers that are not JSON', () => {
  it('make a PubMed record lookup a source failure (503), not a 500', async () => {
    respond(new Response('<html>Service maintenance</html>', { status: 200, headers: { 'content-type': 'text/html' } }));
    const { pubmedRecord } = await import('../pubmed.server');
    const err = await pubmedRecord(String(80_000_000 + Math.floor(Math.random() * 1_000_000))).catch((e: unknown) => e);
    expect(err).toBeInstanceOf(SourceError);
    expect((err as SourceError).kind).toBe('down');
  });
});
