/**
 * Post and comment translation share one paid-for memo and one site-wide ceiling (`lib/ai/translate.server.ts`).
 *
 * Both routes are open to signed-out visitors and call the model. A miss takes one unit from the global allowance and
 * a hit takes none; identical text is translated once whichever route asks; a full allowance answers busy and is
 * not remembered; a member's call is billed to them.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({
  translate: vi.fn(async (text: string, to: string) => `[${to}] ${text}`),
  take: vi.fn(async () => ({ allowed: true, retryAfter: 0 })),
  budget: vi.fn(async (_userId: string | null) => undefined),
  billedTo: [] as string[],
}));

vi.mock('@/lib/ai/text.server', () => ({ translateText: h.translate, isAITextConfigured: () => true }));
vi.mock('@/lib/ai/global-cap.server', () => ({ envCap: (_n: string, d: number) => d, takeGlobalAiUnit: h.take }));
vi.mock('@/lib/ai/budget.server', () => ({ assertAiBudget: h.budget }));
vi.mock('@/lib/ai/metered-fetch.server', () => ({
  withAiUser: (userId: string, fn: () => unknown) => {
    h.billedTo.push(userId);
    return fn();
  },
}));

const { translateShared } = await import('@/lib/ai/translate.server');

let n = 0;
/** A text no other test has used: the memo outlives a test. */
const fresh = () => `text ${++n} ${Math.random()}`;

beforeEach(() => {
  h.translate.mockClear();
  h.take.mockClear().mockResolvedValue({ allowed: true, retryAfter: 0 });
  h.budget.mockClear();
  h.billedTo = [];
});

describe('translateShared', () => {
  it('takes a global unit on a miss and none on a hit', async () => {
    const text = fresh();
    const first = await translateShared(text, 'Spanish', null);
    expect(first).toEqual({ kind: 'text', text: `[Spanish] ${text}`, cached: false });
    const second = await translateShared(text, 'Spanish', null);
    expect(second).toEqual({ kind: 'text', text: `[Spanish] ${text}`, cached: true });
    expect(h.take).toHaveBeenCalledTimes(1);
    expect(h.translate).toHaveBeenCalledTimes(1);
  });

  it('keys by language: another language is another miss', async () => {
    const text = fresh();
    await translateShared(text, 'Spanish', null);
    await translateShared(text, 'French', null);
    expect(h.take).toHaveBeenCalledTimes(2);
  });

  it('answers busy when the allowance is spent, without calling the model or remembering it', async () => {
    const text = fresh();
    h.take.mockResolvedValueOnce({ allowed: false, retryAfter: 7 });
    expect(await translateShared(text, 'German', null)).toEqual({ kind: 'busy', retryAfter: 7 });
    expect(h.translate).not.toHaveBeenCalled();
    expect(await translateShared(text, 'German', null)).toMatchObject({ kind: 'text', cached: false });
    expect(h.translate).toHaveBeenCalledTimes(1);
  });

  it("checks a member's budget and bills the model call to them", async () => {
    await translateShared(fresh(), 'Italian', 'member-1');
    expect(h.budget).toHaveBeenCalledWith('member-1');
    expect(h.billedTo).toEqual(['member-1']);
  });

  it('a spent budget refuses before anything is spent', async () => {
    h.budget.mockRejectedValueOnce(new Error('AI_BUDGET_EXCEEDED'));
    await expect(translateShared(fresh(), 'Italian', 'member-2')).rejects.toThrow('AI_BUDGET_EXCEEDED');
    expect(h.take).not.toHaveBeenCalled();
    expect(h.translate).not.toHaveBeenCalled();
  });
});
