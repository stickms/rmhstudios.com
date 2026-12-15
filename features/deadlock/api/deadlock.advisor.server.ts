import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { refusalBody } from '@/lib/errors/codes';
import { assertAiBudget } from '@/lib/ai/budget.server';
import { withAiUser } from '@/lib/ai/metered-fetch.server';
import { aiQuotaExceeded, envCap } from '@/lib/ai/quota.server';
import { deadlockAdvisorApi } from '@features/deadlock/engine/deadlock.contract';
import { ADVISOR_LIMITS } from '@features/deadlock/engine/advisor';
import { askAdvisor, isAdvisorConfigured } from '@features/deadlock/engine/advisor.server';
import { upstream } from '@features/deadlock/engine/respond.server';

const body = z.object({
  question: z.string().trim().min(2).max(ADVISOR_LIMITS.question),
  heroId: z.number().int().min(1).max(100_000).optional(),
  history: z
    .array(z.object({ role: z.enum(['user', 'assistant']), content: z.string().max(ADVISOR_LIMITS.turnChars * 4) }))
    .max(ADVISOR_LIMITS.turns * 2)
    .optional(),
  locale: z
    .string()
    .regex(/^[a-z]{2}(-[A-Za-z]{2,4})?$/)
    .optional(),
});

/**
 * POST /api/deadlock/advisor: ask the build advisor. Signed in only: each answer is a paid model call, capped per
 * account and site-wide, counted against the member's monthly AI budget and billed to them.
 */
export const route = apiRoute('/api/deadlock/advisor', {
  POST: implement(deadlockAdvisorApi, { rateLimit: 'ai', body }, async ({ userId, body: b }) => {
    if (!isAdvisorConfigured()) return Response.json(refusalBody('AI_UNAVAILABLE'), { status: 503 });
    const limited = await aiQuotaExceeded(userId, {
      prefix: 'deadlock-advisor',
      perUserPerMinute: 6,
      globalPerMinute: 120,
      globalPerDay: envCap('DEADLOCK_ADVISOR_DAILY_CAP', 4_000),
    });
    if (limited) {
      return Response.json(refusalBody('RATE_LIMITED'), {
        status: 429,
        headers: { 'Retry-After': String(limited.retryAfter) },
      });
    }
    await assertAiBudget(userId);
    let answer: Awaited<ReturnType<typeof askAdvisor>> | Response | null;
    try {
      answer = await upstream(() =>
        withAiUser(userId, () =>
          askAdvisor({ question: b.question, heroId: b.heroId ?? null, history: b.history, locale: b.locale }),
        ),
      );
    } catch (err) {
      // The model unreachable or timed out: the page says so and keeps the question. Only the error's name is logged,
      // never its message, which can quote the request.
      console.warn('[deadlock-advisor] model call failed:', (err as Error).name);
      answer = null;
    }
    if (answer instanceof Response) return answer;
    if (!answer?.answer) return Response.json(refusalBody('AI_UNAVAILABLE'), { status: 503 });
    return Response.json(answer, { headers: { 'Cache-Control': 'private, no-store' } });
  }),
});
