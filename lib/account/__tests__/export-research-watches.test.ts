/**
 * The data export (`GET /api/account/export`) carries the member's RMH Research weekly watches under `sprint15`: what
 * they watch, whether the email is on, when it last ran and the papers it has emailed, read for the caller only and
 * bounded, with no row id or user id.
 */
import { describe, expect, it, vi } from 'vitest';

const findMany = vi.hoisted(() =>
  vi.fn(async (_args: unknown) => [
    {
      id: 'cwatch000001',
      picks: 'medieval-trade',
      names: [{ kind: 'keyword', id: 'medieval-trade', name: 'medieval commerce' }],
      email: true,
      lastRunAt: new Date('2026-12-14T15:17:00Z'),
      createdAt: new Date('2026-12-07T10:00:00Z'),
      sentIds: ['W7250388735', 'W7250259443'],
    },
  ]),
);

const emptyModel = new Proxy(
  {},
  {
    get: (_t, method: string) => vi.fn(async () => (method === 'findUnique' || method === 'findFirst' ? null : [])),
  },
);

vi.mock('@/lib/prisma.server', () => ({
  prisma: new Proxy({}, { get: (_t, model: string) => (model === 'researchWatch' ? { findMany } : emptyModel) }),
}));
vi.mock('@/lib/auth', () => ({
  auth: { api: { getSession: vi.fn(async () => ({ user: { id: 'u1' }, session: { id: 's1', userId: 'u1' } })) } },
}));
vi.mock('@/lib/rmhvibe/account-data.server', () => ({ exportVibeData: vi.fn(async () => ({})) }));
vi.mock('@/lib/rmhmusic/learn/account-data.server', () => ({ exportMusicData: vi.fn(async () => ({})) }));
vi.mock('@/lib/listings/listings.server', () => ({ cardListingsForExport: vi.fn(async () => []) }));

const { route } = await import('@/lib/account/api/account.export.server');

describe('account export: research watches', () => {
  it('lists the caller’s watches with their names, email switch and the papers sent, bounded', async () => {
    const request = new Request('https://rmhstudios.com/api/account/export', {
      headers: { cookie: 'better-auth.session_token=t', 'x-forwarded-for': '203.0.113.14' },
    });
    const res = await route.handlers.GET!({ request, params: {} });
    expect(res.status).toBe(200);
    const body = (await res.json()) as { sprint15: { researchWatches: Record<string, unknown>[] } };
    expect(findMany).toHaveBeenCalledWith(expect.objectContaining({ where: { userId: 'u1' }, take: 10 }));
    expect(body.sprint15.researchWatches).toEqual([
      {
        picks: 'medieval-trade',
        names: [{ kind: 'keyword', id: 'medieval-trade', name: 'medieval commerce' }],
        email: true,
        createdAt: '2026-12-07T10:00:00.000Z',
        lastRunAt: '2026-12-14T15:17:00.000Z',
        sentIds: ['W7250388735', 'W7250259443'],
      },
    ]);
  });
});
