import { describe, expect, it } from 'vitest';
import { Engine } from '../engine';
import { checkHeartbeats, recordHeartbeat, runProbes } from '../probes';
import { ctx, memoryStorage, recordingNotifier } from './helpers';

// The off-box checks are the only thing that notices the VPS itself dying.

const env = { SITE_URL: 'https://site.test', STATUS_URL: 'https://status.test' };
const T0 = 1_800_000_000_000;
const noSleep = async () => {};

function fakeSite(state: { up: boolean }): typeof fetch {
  return (async (input: RequestInfo | URL) => {
    const url = String(input);
    if (!state.up) throw new TypeError('fetch failed');
    if (url.startsWith('https://status.test')) return new Response(JSON.stringify({ checkedAt: new Date(T0).toISOString() }));
    if (url.includes('/api/ready')) return new Response('{"status":"ok"}');
    return new Response('<!doctype html><html><body><main></main></body></html>');
  }) as typeof fetch;
}

function setup() {
  const storage = memoryStorage();
  const notifier = recordingNotifier();
  return { storage, notifier, engine: new Engine(storage, notifier, ctx) };
}

describe('runProbes', () => {
  it('needs three consecutive failed minutes to page the site probes and two successes to resolve', async () => {
    const { storage, engine } = setup();
    const site = { up: false };

    await runProbes(engine, storage, env, fakeSite(site), T0, noSleep);
    await runProbes(engine, storage, env, fakeSite(site), T0 + 60_000, noSleep);
    expect(await engine.get('A01')).toBeUndefined();
    expect(await engine.get('A02')).toBeUndefined();

    await runProbes(engine, storage, env, fakeSite(site), T0 + 120_000, noSleep);
    expect((await engine.get('A01'))?.state).toBe('firing');
    expect((await engine.get('A02'))?.state).toBe('firing');

    site.up = true;
    await runProbes(engine, storage, env, fakeSite(site), T0 + 180_000, noSleep);
    expect((await engine.get('A01'))?.state).toBe('firing');
    await runProbes(engine, storage, env, fakeSite(site), T0 + 240_000, noSleep);
    expect((await engine.get('A01'))?.state).toBe('resolved');
  });

  it('writes nothing while everything is healthy', async () => {
    const { storage, engine } = setup();
    await runProbes(engine, storage, env, fakeSite({ up: true }), T0, noSleep);
    expect(storage.data.size).toBe(0);
  });

  it('pages when the status page is serving a stale snapshot', async () => {
    const { storage, engine } = setup();
    const stale = fakeSite({ up: true });
    const later = T0 + 10 * 60_000;
    await runProbes(engine, storage, env, stale, later, noSleep);
    await runProbes(engine, storage, env, stale, later + 60_000, noSleep);
    expect((await engine.get('A03'))?.detail).toMatch(/prober stalled/);
  });
});

describe('false-alarm resistance', () => {
  const route = (handlers: Record<string, () => Response | Promise<Response>>): typeof fetch =>
    (async (input: RequestInfo | URL) => {
      const url = String(input);
      for (const [needle, fn] of Object.entries(handlers)) if (url.includes(needle)) return fn();
      throw new Error(`unrouted ${url}`);
    }) as typeof fetch;
  const statusOk = () => new Response(JSON.stringify({ checkedAt: new Date(T0).toISOString() }));
  const page = () => new Response('<!doctype html><html><body>hi</body></html>');

  it('retries inside the minute: one transient failure never reaches the counters', async () => {
    const { storage, engine } = setup();
    let calls = 0;
    const f = route({
      'status.test': statusOk,
      '/api/ready': () => new Response('{"status":"ok"}'),
      'site.test': () => (++calls === 1 ? new Response('boom', { status: 502 }) : page()),
    });
    for (let i = 0; i < 4; i++) await runProbes(engine, storage, env, f, T0 + i * 60_000, noSleep);
    expect(await engine.get('A01')).toBeUndefined();
  });

  it('treats a degraded (slow but serving) /api/ready as healthy', async () => {
    const { storage, engine } = setup();
    const f = route({
      'status.test': statusOk,
      '/api/ready': () => new Response('{"status":"degraded"}'),
      'site.test': page,
    });
    for (let i = 0; i < 5; i++) await runProbes(engine, storage, env, f, T0 + i * 60_000, noSleep);
    expect(await engine.get('A02')).toBeUndefined();
  });

  it('still pages when readiness is really down (503)', async () => {
    const { storage, engine } = setup();
    const f = route({
      'status.test': statusOk,
      '/api/ready': () => new Response('{"status":"down"}', { status: 503 }),
      'site.test': page,
    });
    for (let i = 0; i < 3; i++) await runProbes(engine, storage, env, f, T0 + i * 60_000, noSleep);
    expect((await engine.get('A02'))?.state).toBe('firing');
  });

  it('does not page when the edge challenges or rate-limits the watchdog', async () => {
    const { storage, engine } = setup();
    const f = route({
      'status.test': statusOk,
      '/api/ready': () => new Response('{"status":"ok"}'),
      'site.test': () => new Response('Just a moment', { status: 403, headers: { 'cf-mitigated': 'challenge' } }),
    });
    for (let i = 0; i < 6; i++) await runProbes(engine, storage, env, f, T0 + i * 60_000, noSleep);
    expect(await engine.get('A01')).toBeUndefined();
  });

  it('a markup change (no #main-content) is not an outage; a non-HTML 200 is', async () => {
    const { storage, engine } = setup();
    const f = route({ 'status.test': statusOk, '/api/ready': () => new Response('{"status":"ok"}'), 'site.test': () => new Response('{"oops":1}') });
    for (let i = 0; i < 3; i++) await runProbes(engine, storage, env, f, T0 + i * 60_000, noSleep);
    expect((await engine.get('A01'))?.detail).toMatch(/not an HTML page/);
  });

  it('reads past a long inlined <head>: <body> starting after 400,000 characters is still a page', async () => {
    const { storage, engine } = setup();
    const long = `<!doctype html><html><head><style>${'a{}'.repeat(140_000)}</style></head><body>hi</body></html>`;
    const f = route({ 'status.test': statusOk, '/api/ready': () => new Response('{"status":"ok"}'), 'site.test': () => new Response(long) });
    for (let i = 0; i < 20; i++) await runProbes(engine, storage, env, f, T0 + i * 60_000, noSleep);
    expect(await engine.get('A01')).toBeUndefined();
  });

  it('follows redirects rather than reading a 301 as down', async () => {
    const { storage, engine } = setup();
    const seen: RequestInit[] = [];
    const f = (async (input: RequestInfo | URL, init?: RequestInit) => {
      seen.push(init ?? {});
      const url = String(input);
      if (url.startsWith('https://status.test')) return statusOk();
      if (url.includes('/api/ready')) return new Response('{"status":"ok"}');
      return page();
    }) as typeof fetch;
    await runProbes(engine, storage, env, f, T0, noSleep);
    expect(seen.every((i) => i.redirect === 'follow')).toBe(true);
  });
});

describe('status-service corroboration', () => {
  const statusBody = (website: string, checkedAt = T0) =>
    JSON.stringify({ status: 'up', checkedAt: new Date(checkedAt).toISOString(), services: [{ name: 'Website', status: website }, { name: 'App readiness', status: 'up' }] });
  const world = (opts: { website: string; statusDown?: boolean; statusAt?: number }): typeof fetch =>
    (async (input: RequestInfo | URL) => {
      const url = String(input);
      if (url.startsWith('https://status.test')) {
        if (opts.statusDown) throw new TypeError('fetch failed');
        return new Response(statusBody(opts.website, opts.statusAt), { status: 200 });
      }
      if (url.includes('/api/ready')) return new Response('{"status":"ok"}');
      return new Response('nope', { status: 500 }); // the watchdog's own view of the site: down
    }) as typeof fetch;

  it('holds the page back while the status service still sees the site up', async () => {
    const { storage, engine } = setup();
    for (let i = 0; i < 14; i++) await runProbes(engine, storage, env, world({ website: 'up' }), T0 + i * 1000, noSleep);
    expect(await engine.get('A01')).toBeUndefined();
  });

  it('still pages after DISPUTED_FAIL_THRESHOLD minutes, naming the disagreement', async () => {
    const { storage, engine } = setup();
    for (let i = 0; i < 15; i++) await runProbes(engine, storage, env, world({ website: 'up' }), T0 + i * 1000, noSleep);
    const a = await engine.get('A01');
    expect(a?.state).toBe('firing');
    expect(a?.detail).toMatch(/status service.*"Website" as up/);
  });

  it('pages at the normal threshold when the status service agrees it is down', async () => {
    const { storage, engine } = setup();
    for (let i = 0; i < 3; i++) await runProbes(engine, storage, env, world({ website: 'down' }), T0 + i * 1000, noSleep);
    expect((await engine.get('A01'))?.state).toBe('firing');
  });

  it('never lets an unreachable or stale status service excuse a failure', async () => {
    for (const w of [world({ website: 'up', statusDown: true }), world({ website: 'up', statusAt: T0 - 10 * 60_000 })]) {
      const { storage, engine } = setup();
      for (let i = 0; i < 3; i++) await runProbes(engine, storage, env, w, T0 + i * 1000, noSleep);
      expect((await engine.get('A01'))?.state).toBe('firing');
    }
  });
});

describe('heartbeats', () => {
  it('stay silent until armed, then page on silence and resolve on the next check-in', async () => {
    const { storage, engine } = setup();
    await checkHeartbeats(storage, engine, T0);
    expect(await engine.list()).toHaveLength(0);

    expect(await recordHeartbeat(storage, engine, 'status', T0)).toBe(true);
    await checkHeartbeats(storage, engine, T0 + 4 * 60_000);
    expect((await engine.get('A03:heartbeat'))?.state).toBe('firing');

    await recordHeartbeat(storage, engine, 'status', T0 + 5 * 60_000);
    expect((await engine.get('A03:heartbeat'))?.state).toBe('resolved');
  });

  it('rejects unknown heartbeat names', async () => {
    const { storage, engine } = setup();
    expect(await recordHeartbeat(storage, engine, 'nope', T0)).toBe(false);
  });
});
