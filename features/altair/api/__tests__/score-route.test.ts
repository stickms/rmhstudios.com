/**
 * `POST /api/altair/score` (legacy self-report): XP is bounded to what the run could have produced, like
 * time, kills and gold. A client sends the XP left inside the level it reached, so an honest run passes;
 * a forged `totalXP` (once only schema-capped at 100M) is refused and never written.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({
  findUnique: vi.fn(),
  update: vi.fn(),
  create: vi.fn(),
}));

vi.mock('@/lib/auth', () => ({
  auth: {
    api: {
      getSession: vi.fn(async () => ({
        user: { id: 'u1', name: 'Pilot' },
        session: { id: 's1', userId: 'u1' },
      })),
    },
  },
}));
vi.mock('@/lib/prisma.server', () => ({
  prisma: { altairPlayer: { findUnique: h.findUnique, update: h.update, create: h.create } },
}));
vi.mock('@/lib/quests/engine.server', () => ({ recordGamePlay: vi.fn() }));

const { route } = await import('@features/altair/api/altair.score.server');

let ip = 0;
function post(body: unknown) {
  ip += 1;
  return route.handlers.POST!({
    request: new Request('https://rmhstudios.com/api/altair/score', {
      method: 'POST',
      headers: {
        'content-type': 'application/json',
        cookie: 'better-auth.session_token=t',
        'x-forwarded-for': `203.0.113.${ip}`,
      },
      body: JSON.stringify(body),
    }),
    params: {},
  });
}

beforeEach(() => {
  h.findUnique.mockReset().mockResolvedValue(null);
  h.update.mockReset().mockResolvedValue({});
  h.create.mockReset().mockResolvedValue({});
});

describe('POST /api/altair/score', () => {
  it('refuses a forged XP total and writes nothing', async () => {
    const res = await post({ timeSurvived: 60, kills: 0, totalXP: 100_000_000 });
    expect(res.status).toBe(400);
    expect(await res.json()).toEqual({ error: 'Implausible run' });
    expect(h.create).not.toHaveBeenCalled();
    expect(h.update).not.toHaveBeenCalled();
  });

  it('refuses XP far beyond what the kills could drop, for a returning player too', async () => {
    h.findUnique.mockResolvedValue({
      id: 'p1',
      bestTime: 10,
      updatedAt: new Date(Date.now() - 3_600_000),
    });
    const res = await post({ timeSurvived: 600, kills: 200, totalXP: 5_000_000 });
    expect(res.status).toBe(400);
    expect(h.update).not.toHaveBeenCalled();
  });

  it('accepts an honest run: the XP left inside the level reached', async () => {
    const res = await post({ timeSurvived: 900, kills: 1200, totalXP: 3_000, gold: 400 });
    expect(res.status).toBe(200);
    expect(h.create).toHaveBeenCalledWith(
      expect.objectContaining({ data: expect.objectContaining({ totalXP: 3_000, totalKills: 1200 }) }),
    );
  });

  it('refuses a fractional XP or kill count', async () => {
    expect((await post({ timeSurvived: 60, kills: 1.5, totalXP: 10 })).status).toBe(400);
    expect((await post({ timeSurvived: 60, kills: 1, totalXP: 10.5 })).status).toBe(400);
    expect(h.create).not.toHaveBeenCalled();
  });
});
