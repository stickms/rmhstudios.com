/**
 * The data export (`GET /api/account/export`) carries the member's RMH Research library under `sprint15`: their
 * saved papers with their tags, private notes, reading status and last page, read for the caller only.
 */
import { describe, expect, it, vi } from 'vitest';

const findMany = vi.hoisted(() =>
  vi.fn(async (_args: unknown) => [
    {
      workId: 'W2045435533',
      title: 'A Programmable Dual-RNA-Guided DNA Endonuclease in Adaptive Bacterial Immunity',
      authors: 'M. Jinek, K. Chylinski et al.',
      year: 2012,
      venue: 'Science',
      doi: '10.1126/science.1225829',
      tags: ['CRISPR'],
      note: 'Read the methods.',
      status: 'reading',
      lastPage: 4,
      createdAt: new Date('2026-12-01T10:00:00Z'),
      updatedAt: new Date('2026-12-02T10:00:00Z'),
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
  prisma: new Proxy({}, { get: (_t, model: string) => (model === 'researchSavedWork' ? { findMany } : emptyModel) }),
}));
vi.mock('@/lib/auth', () => ({
  auth: { api: { getSession: vi.fn(async () => ({ user: { id: 'u1' }, session: { id: 's1', userId: 'u1' } })) } },
}));
vi.mock('@/lib/rmhvibe/account-data.server', () => ({ exportVibeData: vi.fn(async () => ({})) }));
vi.mock('@/lib/rmhmusic/learn/account-data.server', () => ({ exportMusicData: vi.fn(async () => ({})) }));
vi.mock('@/lib/listings/listings.server', () => ({ cardListingsForExport: vi.fn(async () => []) }));

const { route } = await import('@/lib/account/api/account.export.server');

describe('account export: research library', () => {
  it('lists the caller’s saved papers with their notes, tags, status and place', async () => {
    const request = new Request('https://rmhstudios.com/api/account/export', {
      headers: { cookie: 'better-auth.session_token=t', 'x-forwarded-for': '203.0.113.12' },
    });
    const res = await route.handlers.GET!({ request, params: {} });
    expect(res.status).toBe(200);
    const body = (await res.json()) as { sprint15: { researchLibrary: Record<string, unknown>[] } };
    expect(findMany).toHaveBeenCalledWith(expect.objectContaining({ where: { userId: 'u1' } }));
    expect(body.sprint15.researchLibrary).toEqual([
      {
        workId: 'W2045435533',
        title: 'A Programmable Dual-RNA-Guided DNA Endonuclease in Adaptive Bacterial Immunity',
        authors: 'M. Jinek, K. Chylinski et al.',
        year: 2012,
        venue: 'Science',
        doi: '10.1126/science.1225829',
        tags: ['CRISPR'],
        note: 'Read the methods.',
        status: 'reading',
        lastPage: 4,
        createdAt: '2026-12-01T10:00:00.000Z',
        updatedAt: '2026-12-02T10:00:00.000Z',
      },
    ]);
  });
});
