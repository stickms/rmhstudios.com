/**
 * The data export (`GET /api/account/export`) carries the member's RMH Research highlights and margin notes under
 * `sprint15`: each with the paper it belongs to, the passage, their note and tag, read for the caller only and
 * bounded, with no row id or user id.
 */
import { describe, expect, it, vi } from 'vitest';

const findMany = vi.hoisted(() =>
  vi.fn(async (_args: unknown) => [
    {
      page: 3,
      section: 'Results',
      exact: 'Cas9 can be programmed with a single RNA',
      note: 'The claim the rest rests on.',
      tag: 'finding',
      origin: 'member',
      createdAt: new Date('2026-12-14T01:00:00Z'),
      updatedAt: new Date('2026-12-14T02:00:00Z'),
      savedWork: {
        workId: 'W2045435533',
        title: 'A Programmable Dual-RNA-Guided DNA Endonuclease in Adaptive Bacterial Immunity',
      },
    },
  ]),
);

const emptyModel = new Proxy(
  {},
  {
    get: (_t, method: string) => vi.fn(async () => (method === 'findUnique' || method === 'findFirst' ? null : [])),
  },
);

vi.mock('@/lib/db.server', () => ({
  db: new Proxy({}, { get: (_t, model: string) => (model === 'researchHighlight' ? { findMany } : emptyModel) }),
}));
vi.mock('@/lib/auth', () => ({
  auth: { api: { getSession: vi.fn(async () => ({ user: { id: 'u1' }, session: { id: 's1', userId: 'u1' } })) } },
}));
vi.mock('@/lib/rmhvibe/account-data.server', () => ({ exportVibeData: vi.fn(async () => ({})) }));
vi.mock('@/lib/rmhmusic/learn/account-data.server', () => ({ exportMusicData: vi.fn(async () => ({})) }));
vi.mock('@/lib/listings/listings.server', () => ({ cardListingsForExport: vi.fn(async () => []) }));

const { route } = await import('@/lib/account/api/account.export.server');

describe('account export: research highlights', () => {
  it('lists the caller’s highlights with their paper, passage, note and tag, bounded', async () => {
    const request = new Request('https://rmhstudios.com/api/account/export', {
      headers: { cookie: 'better-auth.session_token=t', 'x-forwarded-for': '203.0.113.13' },
    });
    const res = await route.handlers.GET!({ request, params: {} });
    expect(res.status).toBe(200);
    const body = (await res.json()) as { sprint15: { researchHighlights: Record<string, unknown>[] } };
    expect(findMany).toHaveBeenCalledWith(expect.objectContaining({ where: { userId: 'u1' }, take: 20_000 }));
    expect(body.sprint15.researchHighlights).toEqual([
      {
        workId: 'W2045435533',
        title: 'A Programmable Dual-RNA-Guided DNA Endonuclease in Adaptive Bacterial Immunity',
        page: 3,
        section: 'Results',
        exact: 'Cas9 can be programmed with a single RNA',
        note: 'The claim the rest rests on.',
        tag: 'finding',
        origin: 'member',
        createdAt: '2026-12-14T01:00:00.000Z',
        updatedAt: '2026-12-14T02:00:00.000Z',
      },
    ]);
  });
});
