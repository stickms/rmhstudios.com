import { beforeEach, describe, expect, it, vi } from 'vitest';

const executed = vi.hoisted(() =>
  vi.fn(async (_strings: TemplateStringsArray, ..._values: unknown[]) => 1),
);
const deleted = vi.hoisted(() => vi.fn(async () => ({ count: 2 })));
vi.mock('@/lib/db.server', () => ({
  db: { $executeRaw: executed, gameReportGroup: { deleteMany: deleted } },
}));

import { route } from '../api/game.reports.server';
import { gameReportBody, MAX_REPORT_BYTES } from '../schema';
import { pruneReportGroups, reportFingerprint } from '../reports.server';
import { handlersOf } from '@/lib/__tests__/api-handlers-of';
import { report } from './fixtures';

const POST = handlersOf(route).POST!;
let caller = 0;
const send = (body: unknown, ip = `198.51.100.${++caller}`, headers: Record<string, string> = {}) =>
  POST({
    request: new Request('https://rmhstudios.com/api/game/reports', {
      method: 'POST',
      headers: {
        'content-type': 'application/json',
        'x-forwarded-for': ip,
        ...headers,
      },
      body: typeof body === 'string' ? body : JSON.stringify(body),
    }),
    params: {},
  });

beforeEach(() => {
  executed.mockClear();
});

describe('the contract', () => {
  it('takes what the game sends', () => {
    expect(gameReportBody.safeParse(report()).success).toBe(true);
    expect(gameReportBody.safeParse(report({ commit: '', errors: [] })).success).toBe(true);
  });

  it.each([
    ['an unknown field', { ...report(), player: 'x' }],
    ['an unknown field of an error', { ...report(), errors: [{ text: 'x', at: [], where: 'y' }] }],
    ['a missing field', { ...report(), os: undefined }],
    ['a version that is none', report({ version: '0.7' })],
    ['a commit that is none', report({ commit: 'zz' })],
    ['a long text', report({ errors: [{ text: 'x'.repeat(301), at: [] }] })],
    ['a long frame', report({ errors: [{ text: 'x', at: ['y'.repeat(201)] }] })],
    ['31 frames', report({ errors: [{ text: 'x', at: Array(31).fill('y') }] })],
    ['21 errors', report({ errors: Array(21).fill({ text: 'x', at: [] }) })],
    ['a kind of its own', { ...report(), kind: 'other' }],
    ['time that runs backwards', report({ seconds: -1 })],
  ])('refuses %s', (_name, body) => {
    expect(gameReportBody.safeParse(body).success).toBe(false);
  });
});

describe('reportFingerprint', () => {
  const of = (text: string, frame: string, kind: 'broke' | 'error' = 'error') =>
    reportFingerprint(report({ kind, errors: [{ text, at: [frame, 'deeper'] }] }));

  it('joins what differs only in numbers and deeper frames', () => {
    expect(of('index 3 out of 8', 'a.gd:10 in f')).toBe(of('index 12 out of 20', 'a.gd:99 in f'));
    expect(of('x', 'a.gd in f')).toBe(
      reportFingerprint(report({ errors: [{ text: 'x', at: ['a.gd in f', 'elsewhere'] }] })),
    );
  });

  it('parts the kind, the text and the place', () => {
    const one = of('x', 'a.gd in f');
    expect(of('x', 'a.gd in f', 'broke')).not.toBe(one);
    expect(of('y', 'a.gd in f')).not.toBe(one);
    expect(of('x', 'b.gd in f')).not.toBe(one);
  });
});

describe('POST /api/game/reports', () => {
  it('answers 204 and stores only the scrubbed report, no address', async () => {
    const body = report({ errors: [{ text: 'no /home/bob/save', at: [] }] });
    const res = await send(body, '203.0.113.99');
    expect(res.status).toBe(204);
    expect(await res.text()).toBe('');
    const stored = JSON.stringify(executed.mock.calls[0]!.slice(1));
    expect(stored).toContain('/home/*/save');
    expect(stored).not.toContain('bob');
    expect(stored).not.toContain('203.0.113.99');
  });

  it('refuses an unknown field with 400 and stores nothing', async () => {
    expect((await send({ ...report(), account: 'x' })).status).toBe(400);
    expect(executed).not.toHaveBeenCalled();
  });

  it('refuses a body over 32 KB', async () => {
    expect((await send(' '.repeat(MAX_REPORT_BYTES + 1))).status).toBe(413);
    expect(executed).not.toHaveBeenCalled();
  });

  it('takes ten an hour from one address, whatever the site’s multiplier', async () => {
    for (let i = 0; i < 10; i++) expect((await send(report(), '192.0.2.7')).status).toBe(204);
    const over = await send(report(), '192.0.2.7');
    expect(over.status).toBe(429);
    expect(Number(over.headers.get('retry-after'))).toBeGreaterThan(0);
    expect(executed).toHaveBeenCalledTimes(10);
  });
});

describe('retention', () => {
  it('deletes groups not seen for nearly 90 days, so that none is older at the next run', async () => {
    const now = Date.UTC(2027, 3, 1);
    expect(await pruneReportGroups(now)).toBe(2);
    expect(deleted).toHaveBeenCalledWith({
      where: { lastSeenAt: { lt: new Date(now - 89 * 86_400_000) } },
    });
  });
});
