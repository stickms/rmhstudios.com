/**
 * POST /api/user-builds/$id/unlock (security audit, lib n-z): money path.
 *
 * - The buyer sends the price they were shown; the charge is taken only at that price, re-read under a row lock
 *   inside the transaction. A seller who raises the price between page load and click charges nothing.
 * - A PRIVATE build answers as a missing one to anyone but its owner or an admin: no reveal, no charge.
 *
 * Prisma, the ledger and the session are faked.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOf } from '@/lib/__tests__/api-handlers-of';

const h = vi.hoisted(() => {
  const tx = {
    $queryRaw: vi.fn(async (..._args: unknown[]): Promise<{ price: number | null; userId: string }[]> => []),
    buildUnlock: { create: vi.fn(async () => ({})) },
  };
  return {
    getSession: vi.fn(),
    transferCoins: vi.fn(async () => ({})),
    tx,
    prisma: {
      userBuild: { findUnique: vi.fn() },
      buildUnlock: { findUnique: vi.fn(async (): Promise<{ id: string } | null> => null) },
      $transaction: vi.fn(async (fn: (t: typeof tx) => unknown) => fn(tx)),
    },
  };
});

vi.mock('@tanstack/react-router', () => ({
  createFileRoute: () => (config: unknown) => ({ options: config }),
}));
vi.mock('@/lib/auth', () => ({ auth: { api: { getSession: h.getSession } } }));
vi.mock('@/lib/prisma.server', () => ({ prisma: h.prisma }));
vi.mock('@/lib/rate-limit', () => ({ rateLimit: () => ({ allowed: true }), getClientIp: () => '1.2.3.4' }));
vi.mock('@/lib/economy/ledger.server', () => ({ transferCoins: h.transferCoins }));
vi.mock('@/lib/notifications.server', () => ({ createNotification: vi.fn(async () => ({})) }));
vi.mock('@/lib/achievements/engine.server', () => ({ grantAchievement: vi.fn(async () => ({})) }));

import { Route } from '@/app/routes/api/user-builds/$id/unlock';

type Handler = (a: { request: Request; params: Record<string, string> }) => Promise<Response>;
const POST = handlersOf<Handler>(Route).POST!;

const call = (body: unknown) =>
  POST({
    params: { id: 'b1' },
    request: new Request('https://rmhstudios.com/api/user-builds/b1/unlock', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    }),
  });

const REVEAL = { readme: '# secret', repoUrl: 'https://git.example/r', demoUrl: 'https://demo.example' };
const build = (over: Record<string, unknown> = {}) => ({
  id: 'b1',
  userId: 'seller',
  price: 50,
  visibility: 'PUBLIC',
  ...REVEAL,
  ...over,
});

beforeEach(() => {
  vi.clearAllMocks();
  h.getSession.mockResolvedValue({ user: { id: 'buyer', name: 'Buyer', isAdmin: false } });
  h.prisma.buildUnlock.findUnique.mockResolvedValue(null);
  h.tx.$queryRaw.mockResolvedValue([{ price: 50, userId: 'seller' }]);
});

describe('the price the buyer saw', () => {
  it('is required', async () => {
    h.prisma.userBuild.findUnique.mockResolvedValue(build());
    const res = await call({});
    expect(res.status).toBe(400);
    expect(h.transferCoins).not.toHaveBeenCalled();
  });

  it('charges that price, read again under a row lock', async () => {
    h.prisma.userBuild.findUnique.mockResolvedValue(build());
    const res = await call({ expectedPrice: 50 });
    expect(res.status).toBe(200);
    expect(await res.json()).toMatchObject({ success: true, ...REVEAL });
    const sql = (h.tx.$queryRaw.mock.calls[0]![0] as TemplateStringsArray).join('?');
    expect(sql).toContain('FOR UPDATE');
    expect(h.transferCoins).toHaveBeenCalledWith('buyer', 'seller', 50, expect.objectContaining({ fee: 5 }));
    expect(h.tx.buildUnlock.create).toHaveBeenCalledWith({ data: { userId: 'buyer', buildId: 'b1', pricePaid: 50 } });
  });

  it('charges nothing when the seller raised the price after the page loaded', async () => {
    h.prisma.userBuild.findUnique.mockResolvedValue(build({ price: 5 }));
    h.tx.$queryRaw.mockResolvedValue([{ price: 500_000, userId: 'seller' }]);
    const res = await call({ expectedPrice: 5 });
    expect(res.status).toBe(409);
    const body = (await res.json()) as Record<string, unknown>;
    expect(body).toMatchObject({ code: 'BUILD_PRICE_CHANGED', price: 500_000 });
    expect(body.readme).toBeUndefined();
    expect(h.transferCoins).not.toHaveBeenCalled();
    expect(h.tx.buildUnlock.create).not.toHaveBeenCalled();
  });

  it('a buyer who sent 0 for a paid build is never charged', async () => {
    h.prisma.userBuild.findUnique.mockResolvedValue(build());
    const res = await call({ expectedPrice: 0 });
    expect(res.status).toBe(409);
    expect(h.transferCoins).not.toHaveBeenCalled();
  });
});

describe('a private build', () => {
  for (const price of [0, 50]) {
    it(`at price ${price} is a missing build to another member: no reveal, no charge`, async () => {
      h.prisma.userBuild.findUnique.mockResolvedValue(build({ visibility: 'PRIVATE', price }));
      const res = await call({ expectedPrice: price });
      expect(res.status).toBe(404);
      const body = (await res.json()) as Record<string, unknown>;
      expect(body).toMatchObject({ code: 'BUILD_NOT_FOUND' });
      expect(body.readme).toBeUndefined();
      expect(body.repoUrl).toBeUndefined();
      expect(h.prisma.$transaction).not.toHaveBeenCalled();
      expect(h.transferCoins).not.toHaveBeenCalled();
    });
  }

  it('still opens for its owner', async () => {
    h.getSession.mockResolvedValue({ user: { id: 'seller', name: 'Seller', isAdmin: false } });
    h.prisma.userBuild.findUnique.mockResolvedValue(build({ visibility: 'PRIVATE' }));
    const res = await call({ expectedPrice: 50 });
    expect(res.status).toBe(200);
    expect(await res.json()).toMatchObject({ ...REVEAL, alreadyUnlocked: true });
    expect(h.transferCoins).not.toHaveBeenCalled();
  });

  it('is visible to an admin, as on the detail route', async () => {
    h.getSession.mockResolvedValue({ user: { id: 'admin', name: 'Admin', isAdmin: true } });
    h.prisma.userBuild.findUnique.mockResolvedValue(build({ visibility: 'PRIVATE', price: 0 }));
    const res = await call({ expectedPrice: 0 });
    expect(res.status).toBe(200);
  });
});
