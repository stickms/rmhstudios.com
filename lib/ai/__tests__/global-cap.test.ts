/**
 * The site-wide minute and day allowance for an AI feature anonymous visitors can reach (`lib/ai/global-cap.server.ts`)
 * and the bounds on what one thread summary sends the model (`threadTranscript`).
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({
  redisRateLimit: vi.fn(async (..._a: unknown[]): Promise<{ allowed: boolean; retryAfter: number } | null> => null),
}));
vi.mock('@/lib/redis.server', () => ({ redisRateLimit: h.redisRateLimit }));

import { envCap, takeGlobalAiUnit } from '@/lib/ai/global-cap.server';
import { COMMENT_CHARS, POST_CHARS, TRANSCRIPT_CHARS, threadTranscript } from '@/lib/ai/summarize.server';

let n = 0;
const caps = (perMinute: number, perDay: number) => ({ prefix: `cap-test-${++n}`, perMinute, perDay });

beforeEach(() => {
  h.redisRateLimit.mockReset();
  h.redisRateLimit.mockResolvedValue(null);
});

describe('takeGlobalAiUnit', () => {
  it('stops at the minute ceiling, whoever is asking', async () => {
    const c = caps(3, 100);
    const results = [];
    for (let i = 0; i < 5; i++) results.push((await takeGlobalAiUnit(c)).allowed);
    expect(results).toEqual([true, true, true, false, false]);
  });

  it('stops at the day ceiling', async () => {
    const c = caps(100, 2);
    const results = [];
    for (let i = 0; i < 4; i++) results.push((await takeGlobalAiUnit(c)).allowed);
    expect(results).toEqual([true, true, false, false]);
  });

  it('uses the shared Redis counters when they answer, minute first', async () => {
    const c = caps(5, 50);
    h.redisRateLimit.mockResolvedValueOnce({ allowed: false, retryAfter: 42 });
    expect(await takeGlobalAiUnit(c)).toEqual({ allowed: false, retryAfter: 42 });
    expect(h.redisRateLimit).toHaveBeenCalledTimes(1);
    expect(h.redisRateLimit).toHaveBeenCalledWith(`${c.prefix}:global:minute`, 5, 60_000);

    h.redisRateLimit.mockResolvedValueOnce({ allowed: true, retryAfter: 0 });
    h.redisRateLimit.mockResolvedValueOnce({ allowed: false, retryAfter: 3600 });
    expect(await takeGlobalAiUnit(c)).toEqual({ allowed: false, retryAfter: 3600 });
    expect(h.redisRateLimit).toHaveBeenLastCalledWith(`${c.prefix}:global:day`, 50, 86_400_000);
  });
});

describe('envCap', () => {
  it('reads a positive whole number and falls back otherwise', () => {
    vi.stubEnv('CAP_TEST', '12.7');
    expect(envCap('CAP_TEST', 5)).toBe(12);
    for (const bad of ['', '0', '-3', 'lots']) {
      vi.stubEnv('CAP_TEST', bad);
      expect(envCap('CAP_TEST', 5)).toBe(5);
    }
    vi.unstubAllEnvs();
  });
});

describe('threadTranscript', () => {
  it('cuts the post, each comment and the whole transcript', () => {
    const transcript = threadTranscript({
      post: { author: 'op', content: 'p'.repeat(POST_CHARS * 5) },
      comments: Array.from({ length: 80 }, (_, i) => ({ author: `c${i}`, content: 'x'.repeat(2000) })),
    });
    expect(transcript.length).toBeLessThanOrEqual(TRANSCRIPT_CHARS);
    const [post, ...comments] = transcript.split('\n');
    expect(post!.length).toBeLessThanOrEqual(POST_CHARS + 20);
    expect(comments.length).toBeGreaterThan(3);
    for (const line of comments) expect(line.length).toBeLessThanOrEqual(COMMENT_CHARS + 90);
  });

  it('keeps a short thread whole', () => {
    const thread = {
      post: { author: 'op', content: 'Which film first?' },
      comments: [
        { author: 'a', content: 'Iron Man' },
        { author: 'b', content: 'Captain America' },
        { author: 'c', content: 'Release order' },
      ],
    };
    expect(threadTranscript(thread)).toBe(
      'POST by op: Which film first?\n- a: Iron Man\n- b: Captain America\n- c: Release order',
    );
  });
});
