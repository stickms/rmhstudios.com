/**
 * Paid model routes that spend on a member's behalf (security audit, lib n-z): money path.
 *
 * - `withAiUser` attributes a metered call (`meteredAiFetch`) to the member, so `assertAiBudget` can see the spend;
 *   outside it a call stays a platform row.
 * - `aiQuotaExceeded` caps the rate per account and site-wide, per minute and per day.
 * - Persona chat and the study tutor refuse with 402 when the month is spent and 429 when a bucket is, before any
 *   model call, and run the call billed to the member.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOf } from '@/lib/__tests__/api-handlers-of';

const h = vi.hoisted(() => ({
  recordAiUsage: vi.fn(async (_row: { userId: string | null }) => {}),
  redisRateLimit: vi.fn(
    async (_key: string, _limit: number, _windowMs: number): Promise<{ allowed: boolean; retryAfter: number } | null> =>
      null,
  ),
  assertAiBudget: vi.fn(async (_userId: string | null) => {}),
  billedDuringReply: [] as (string | null)[],
  generatePersonaReply: vi.fn(),
  tutorAnswer: vi.fn(),
}));

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    aiPersona: {
      findUnique: async () => ({
        id: 'p1',
        name: 'P',
        systemPrompt: 's',
        isPublic: true,
        moderatedAt: null,
        ownerId: 'owner',
      }),
    },
  },
}));
vi.mock('@/lib/auth', () => ({
  auth: { api: { getSession: async () => ({ user: { id: 'u1', isAdmin: false } }) } },
}));
vi.mock('@/lib/ai/provider.server', () => ({ recordAiUsage: h.recordAiUsage }));
vi.mock('@/lib/ai/timed-fetch.server', () => ({
  timedAiFetch: async () =>
    new Response(JSON.stringify({ usage: { prompt_tokens: 10, completion_tokens: 2 } }), {
      headers: { 'content-type': 'application/json' },
    }),
  aiCallLabel: () => 'deepseek:chat',
}));
vi.mock('@/lib/redis.server', () => ({ redisRateLimit: h.redisRateLimit }));
vi.mock('@/lib/ai/budget.server', () => ({ assertAiBudget: h.assertAiBudget }));
vi.mock('@/lib/personas/chat.server', () => ({ generatePersonaReply: h.generatePersonaReply }));
vi.mock('@/lib/personas/moderation.server', () => ({ personaVisibleTo: () => true }));
vi.mock('@/lib/rmhstudy/tutor.server', () => ({ tutorAnswer: h.tutorAnswer, isTutorConfigured: () => true }));

import { AppError } from '@/lib/errors/codes';
import { billedAiUser, meteredAiFetch, withAiUser } from '@/lib/ai/metered-fetch.server';
import { aiQuotaExceeded, envCap } from '@/lib/ai/quota.server';
import { route as personaChat } from '@/lib/personas/api/personas.$id.chat.server';
import { route as tutor } from '@/lib/study/api/study.tutor.server';

type Handler = (a: { request: Request; params: Record<string, string> }) => Promise<Response>;

const post = (fn: Handler, body: unknown) =>
  fn({
    params: { id: 'p1' },
    request: new Request('https://rmhstudios.com/api/x', {
      method: 'POST',
      headers: {
        cookie: 'better-auth.session_token=abc',
        'content-type': 'application/json',
        'cf-connecting-ip': `${Math.random()}`,
      },
      body: JSON.stringify(body),
    }),
  });

beforeEach(() => {
  vi.clearAllMocks();
  h.billedDuringReply.length = 0;
  h.redisRateLimit.mockResolvedValue(null);
  h.assertAiBudget.mockResolvedValue(undefined);
  h.generatePersonaReply.mockImplementation(async () => {
    h.billedDuringReply.push(billedAiUser());
    return 'hello';
  });
  h.tutorAnswer.mockImplementation(async () => {
    h.billedDuringReply.push(billedAiUser());
    return 'answer';
  });
});

describe('billing a metered call to a member', () => {
  const chat = () =>
    meteredAiFetch('persona-chat')('https://api.deepseek.com/v1/chat/completions', {
      method: 'POST',
      body: JSON.stringify({ model: 'deepseek-v4-flash', messages: [{ role: 'user', content: 'hi' }] }),
    });

  it('records the member inside withAiUser', async () => {
    await withAiUser('u1', chat);
    await vi.waitFor(() => expect(h.recordAiUsage).toHaveBeenCalled());
    expect(h.recordAiUsage.mock.calls[0]![0]).toMatchObject({ userId: 'u1', task: 'persona-chat', inTokens: 10 });
  });

  it('keeps a platform row outside it', async () => {
    await chat();
    await vi.waitFor(() => expect(h.recordAiUsage).toHaveBeenCalled());
    expect(h.recordAiUsage.mock.calls[0]![0]).toMatchObject({ userId: null });
  });
});

describe('aiQuotaExceeded', () => {
  const q = { prefix: 'test-quota', perUserPerMinute: 3, globalPerMinute: 100, globalPerDay: 1000 };

  it('refuses when a site-wide bucket is spent, whoever asks', async () => {
    h.redisRateLimit.mockImplementation(async (key: string) =>
      key.endsWith(':global:day') ? { allowed: false, retryAfter: 3600 } : { allowed: true, retryAfter: 0 },
    );
    expect(await aiQuotaExceeded('fresh-account', q)).toEqual({ retryAfter: 3600 });
  });

  it('keys the per-account bucket by the account, in memory when Redis is absent', async () => {
    for (let i = 0; i < 3; i++) expect(await aiQuotaExceeded('acct-a', q)).toBeNull();
    expect(await aiQuotaExceeded('acct-a', q)).not.toBeNull();
    expect(await aiQuotaExceeded('acct-b', q)).toBeNull();
  });

  it('reads a positive cap from the environment, else the default', () => {
    vi.stubEnv('TEST_DAILY_CAP', '42');
    expect(envCap('TEST_DAILY_CAP', 7)).toBe(42);
    vi.stubEnv('TEST_DAILY_CAP', 'lots');
    expect(envCap('TEST_DAILY_CAP', 7)).toBe(7);
    vi.stubEnv('TEST_DAILY_CAP', '0');
    expect(envCap('TEST_DAILY_CAP', 7)).toBe(7);
    vi.unstubAllEnvs();
  });
});

describe.each([
  ['persona chat', () => handlersOf<Handler>(personaChat).POST!, { message: 'hi' }, h.generatePersonaReply],
  ['study tutor', () => handlersOf<Handler>(tutor).POST!, { question: 'why?' }, h.tutorAnswer],
] as const)('%s', (_name, route, body, model) => {
  it('refuses with 402 when the month is spent, before the model call', async () => {
    h.assertAiBudget.mockRejectedValue(new AppError('AI_BUDGET_EXCEEDED', { limit: 1, spent: 1 }));
    const res = await post(route(), body);
    expect(res.status).toBe(402);
    expect(model).not.toHaveBeenCalled();
  });

  it('refuses with 429 when the site-wide day is spent, before the model call', async () => {
    h.redisRateLimit.mockImplementation(async (key: string) =>
      key.endsWith(':global:day') ? { allowed: false, retryAfter: 60 } : { allowed: true, retryAfter: 0 },
    );
    const res = await post(route(), body);
    expect(res.status).toBe(429);
    expect(res.headers.get('Retry-After')).toBe('60');
    expect(model).not.toHaveBeenCalled();
  });

  it('runs the model call billed to the member', async () => {
    const res = await post(route(), body);
    expect(res.status).toBe(200);
    expect(h.assertAiBudget).toHaveBeenCalledWith('u1');
    expect(h.billedDuringReply).toEqual(['u1']);
  });
});
