import { describe, it, expect, beforeEach, vi } from 'vitest';

const { upsertMock, updateManyMock } = vi.hoisted(() => ({
  upsertMock: vi.fn(),
  updateManyMock: vi.fn(),
}));
vi.mock('@/lib/prisma.server', () => ({
  prisma: { imageGenBudget: { upsert: upsertMock, updateMany: updateManyMock } },
}));

import {
  tryConsumeImageBudget,
  tryConsumeUserImageBudget,
  releaseUserImageBudget,
  imageDailyCap,
  userImageDailyCap,
  userBudgetKey,
  todayKey,
} from '@/lib/rmhark-ai/image-budget.server';

beforeEach(() => {
  upsertMock.mockReset();
  updateManyMock.mockReset();
  delete process.env.XAI_IMAGE_DAILY_CAP;
  delete process.env.XAI_IMAGE_USER_DAILY_CAP;
});

describe('tryConsumeImageBudget', () => {
  it('allows when under cap (one row incremented)', async () => {
    upsertMock.mockResolvedValueOnce({});
    updateManyMock.mockResolvedValueOnce({ count: 1 });
    expect(await tryConsumeImageBudget()).toBe(true);
  });

  it('denies when at cap (no row matched the count<cap filter)', async () => {
    upsertMock.mockResolvedValueOnce({});
    updateManyMock.mockResolvedValueOnce({ count: 0 });
    expect(await tryConsumeImageBudget()).toBe(false);
  });

  it('fails closed on DB error', async () => {
    upsertMock.mockRejectedValueOnce(new Error('db down'));
    expect(await tryConsumeImageBudget()).toBe(false);
  });
});

describe('imageDailyCap', () => {
  it('defaults to 50', () => {
    expect(imageDailyCap()).toBe(50);
  });
  it('reads a positive env override', () => {
    process.env.XAI_IMAGE_DAILY_CAP = '10';
    expect(imageDailyCap()).toBe(10);
  });
  it('ignores invalid env and uses default', () => {
    process.env.XAI_IMAGE_DAILY_CAP = 'nope';
    expect(imageDailyCap()).toBe(50);
  });
});

describe('todayKey', () => {
  it('formats a UTC date as YYYY-MM-DD', () => {
    expect(todayKey(new Date('2026-06-22T23:59:00Z'))).toBe('2026-06-22');
  });
});

describe('per-member allowance', () => {
  it('reserves from the member\'s own row, capped at the per-member limit', async () => {
    upsertMock.mockResolvedValueOnce({});
    updateManyMock.mockResolvedValueOnce({ count: 1 });
    expect(await tryConsumeUserImageBudget('u1')).toBe(true);
    const day = userBudgetKey('u1');
    expect(upsertMock.mock.calls[0]![0].where).toEqual({ day });
    expect(updateManyMock.mock.calls[0]![0].where).toEqual({ day, count: { lt: 5 } });
  });

  it('denies once the member has used today\'s allowance', async () => {
    upsertMock.mockResolvedValueOnce({});
    updateManyMock.mockResolvedValueOnce({ count: 0 });
    expect(await tryConsumeUserImageBudget('u1')).toBe(false);
  });

  it('fails closed on DB error', async () => {
    upsertMock.mockRejectedValueOnce(new Error('db down'));
    expect(await tryConsumeUserImageBudget('u1')).toBe(false);
  });

  it('releases a unit without going below zero', async () => {
    updateManyMock.mockResolvedValueOnce({ count: 1 });
    await releaseUserImageBudget('u1');
    expect(updateManyMock.mock.calls[0]![0]).toEqual({
      where: { day: userBudgetKey('u1'), count: { gt: 0 } },
      data: { count: { decrement: 1 } },
    });
  });

  it('keys never fall inside a month\'s range of date keys', () => {
    const key = userBudgetKey('u1', new Date('2026-12-09T10:00:00Z'));
    expect(key).toBe('user:u1:2026-12-09');
    // readLoad sums `day >= '2026-12' AND day < '2027-01'`.
    expect(key >= '2026-12' && key < '2027-01').toBe(false);
  });

  it('reads a positive env override for the per-member cap', () => {
    expect(userImageDailyCap()).toBe(5);
    process.env.XAI_IMAGE_USER_DAILY_CAP = '2';
    expect(userImageDailyCap()).toBe(2);
  });
});
