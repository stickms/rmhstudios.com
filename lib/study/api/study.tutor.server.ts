import { refusalBody } from '@/lib/errors/codes';
import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { rateLimit, getClientIp } from '@/lib/rate-limit';
import { z } from 'zod';
import { tutorAnswer, isTutorConfigured } from '@/lib/rmhstudy/tutor.server';
import { assertAiBudget } from '@/lib/ai/budget.server';
import { withAiUser } from '@/lib/ai/metered-fetch.server';
import { aiQuotaExceeded, envCap } from '@/lib/ai/quota.server';

const schema = z.object({ question: z.string().min(1).max(1000) });

/** POST /api/study/tutor — ask the AI study tutor a question. */
export const route = apiRoute('/api/study/tutor', {
  POST: defineHandler({}, async ({ request, userId }) => {
    if (!isTutorConfigured())
      return Response.json({ ...refusalBody('STUDY_TUTOR_OFFLINE') }, { status: 503 });

    const ip = getClientIp(request);
    const { allowed } = rateLimit(ip, { limit: 20, windowMs: 60_000, prefix: 'study-tutor' });
    if (!allowed) return Response.json({ ...refusalBody('STUDY_TUTOR_SLOW') }, { status: 429 });

    const body = await request.json().catch(() => ({}));
    const parsed = schema.safeParse(body);
    if (!parsed.success) return Response.json({ error: 'Invalid question' }, { status: 400 });

    // A paid model call: a per-account and a site-wide cap on the rate, the member's monthly AI budget on the
    // total, and the spend attributed to the member so the budget can see it.
    const limited = await aiQuotaExceeded(userId, {
      prefix: 'study-tutor',
      perUserPerMinute: 20,
      globalPerMinute: 300,
      globalPerDay: envCap('STUDY_TUTOR_DAILY_CAP', 10_000),
    });
    if (limited) {
      return Response.json(
        { ...refusalBody('STUDY_TUTOR_SLOW') },
        { status: 429, headers: { 'Retry-After': String(limited.retryAfter) } },
      );
    }
    await assertAiBudget(userId);

    const answer = await withAiUser(userId, () => tutorAnswer(parsed.data.question.trim()));
    return Response.json({ answer });
  }),
});
