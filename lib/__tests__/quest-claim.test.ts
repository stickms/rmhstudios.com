/**
 * Claiming a quest pays. The "Quest Master" achievement carries coins of its own, so it unlocks at its target count
 * of claims and not at the first one.
 */
import { describe, expect, it, vi } from 'vitest';

const grant = vi.fn(async () => true);
const progress = vi.fn(async () => false);

vi.mock('@/lib/db.server', () => ({
  db: {
    $transaction: async (fn: (tx: unknown) => unknown) =>
      fn({ userQuest: { updateMany: async () => ({ count: 1 }) } }),
    userQuest: { count: async () => 1 },
  },
}));
vi.mock('@/lib/economy/ledger.server', () => ({ creditCoins: vi.fn() }));
vi.mock('@/lib/xp/engine.server', () => ({ awardXp: vi.fn() }));
vi.mock('@/lib/achievements/engine.server', () => ({ grantAchievement: grant, progressAchievement: progress }));

const { claimQuest } = await import('@/lib/quests/engine.server');

describe('claimQuest', () => {
  it('counts the claim toward Quest Master and does not grant it outright', async () => {
    await claimQuest('u', 'd.checkin');
    expect(progress).toHaveBeenCalledWith('u', 'special.quest_master', { setProgress: 1 });
    expect(grant).not.toHaveBeenCalled();
  });
});
