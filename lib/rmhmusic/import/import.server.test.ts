import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({
  runTask: vi.fn(),
  used: 0,
  admin: false,
  tier: 'free',
  budget: vi.fn(async () => {}),
}));
vi.mock('@/lib/ai/provider.server', async (orig) => ({
  ...(await orig<typeof import('@/lib/ai/provider.server')>()),
  runTask: h.runTask,
  isAiConfigured: () => true,
}));
vi.mock('@/lib/ai/budget.server', () => ({ assertAiBudget: h.budget }));
vi.mock('@/lib/entitlements', () => ({ getUserTier: async () => h.tier }));
vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    user: { findUnique: async () => ({ isAdmin: h.admin }) },
    $queryRaw: async () => [{ n: BigInt(h.used) }],
  },
}));

import { importPage, importQuota, PAGE_CAPS, readReply } from './import.server';

const GOOD = {
  score: {
    v: 1,
    meta: {
      fifths: 0,
      beats: 4,
      beatType: 4,
      bpm: 90,
      pickup: 0,
      tuning: [40, 45, 50, 55, 59, 64],
      capo: 0,
      clef: 'treble',
      display: 'staff',
    },
    measures: [
      { events: [{ kind: 'note', heads: [{ pitch: { letter: 'C', alter: 0, octave: 4 } }], dur: 'w', dots: 0 }] },
    ],
  },
  warnings: ['skipped lyrics'],
};
const body = { strips: ['data:image/png;base64,AAAA'], instrument: 'guitar' as const };

beforeEach(() => {
  h.runTask.mockReset().mockResolvedValue(JSON.stringify(GOOD));
  h.budget.mockClear();
  h.used = 0;
  h.admin = false;
  h.tier = 'free';
});

describe('importQuota', () => {
  it('counts pages against the tier cap, and admins have none', async () => {
    h.used = 2;
    expect(await importQuota('u')).toEqual({ used: 2, limit: PAGE_CAPS.free, left: PAGE_CAPS.free - 2 });
    h.admin = true;
    expect(await importQuota('u')).toEqual({ used: 2, limit: null, left: null });
  });
});

describe('readReply', () => {
  it('accepts a fenced reply and reports validation problems', () => {
    expect(readReply('```json\n' + JSON.stringify(GOOD) + '\n```')).toMatchObject({
      ok: true,
      warnings: ['skipped lyrics'],
    });
    const bad = readReply(JSON.stringify({ score: { v: 1 } }));
    expect(bad.ok).toBe(false);
    expect(readReply('no json here').ok).toBe(false);
  });
});

describe('importPage', () => {
  it('returns a validated score, the warnings and the page left, passing the images to the vision task', async () => {
    const r = await importPage('u', body);
    expect(r.doc.measures).toHaveLength(1);
    expect(r.warnings).toEqual(['skipped lyrics']);
    expect(r.quota).toEqual({ used: 1, limit: PAGE_CAPS.free, left: PAGE_CAPS.free - 1 });
    const [task, , , opts] = h.runTask.mock.calls[0]!;
    expect(task).toBe('music-import');
    expect(opts).toMatchObject({ images: body.strips, json: true, promptId: 'music-import' });
  });

  it('retries once with the validation errors, logged so the retry is not a page', async () => {
    h.runTask.mockResolvedValueOnce(JSON.stringify({ score: { v: 1 } }));
    const r = await importPage('u', body);
    expect(r.doc.measures).toHaveLength(1);
    expect(h.runTask).toHaveBeenCalledTimes(2);
    expect(h.runTask.mock.calls[1]![2]).toMatch(/not valid/);
    expect(h.runTask.mock.calls[1]![3]).toMatchObject({ promptId: 'music-import-retry' });
  });

  it('gives up after one retry', async () => {
    h.runTask.mockResolvedValue('nope');
    await expect(importPage('u', body)).rejects.toMatchObject({ code: 'AI_UNAVAILABLE' });
    expect(h.runTask).toHaveBeenCalledTimes(2);
  });

  it('refuses at the tier cap with the 402 envelope, before any model call', async () => {
    h.used = PAGE_CAPS.free;
    await expect(importPage('u', body)).rejects.toMatchObject({ code: 'AI_BUDGET_EXCEEDED' });
    expect(h.runTask).not.toHaveBeenCalled();
  });

  it('lets an admin past the cap and the money budget', async () => {
    h.admin = true;
    h.used = 999;
    await expect(importPage('u', body)).resolves.toMatchObject({ quota: { limit: null, left: null } });
    expect(h.budget).not.toHaveBeenCalled();
  });

  it('passes the note and the previous result into a re-run', async () => {
    await importPage('u', { ...body, note: 'bar 2 is wrong', previous: GOOD.score as never });
    const user = h.runTask.mock.calls[0]![2] as string;
    expect(user).toContain('bar 2 is wrong');
    expect(user).toContain('"measures"');
  });
});
