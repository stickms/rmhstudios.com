import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { envCap, takeGlobalAiUnit, type GlobalAiCaps } from '@/lib/ai/global-cap.server';
import { askDunesdayApi } from '@/lib/dunesday/ask.contract';
import { dunesdayAskSchema } from '@/lib/dunesday/ask-schema';
import { answerDunesdayQuestion, isAITextConfigured } from '@/lib/dunesday/assistant.server';

/**
 * Every question is a model call, and anyone may ask, so the calls have a site-wide ceiling on top of the per-IP
 * limit: per minute and per day, across every caller and process (`lib/ai/global-cap.server.ts`).
 */
const ASK_CAPS: GlobalAiCaps = {
  prefix: 'dunesday-ask',
  perMinute: envCap('DUNESDAY_AI_GLOBAL_PER_MINUTE', 120),
  perDay: envCap('DUNESDAY_AI_DAILY_CAP', 3000),
};

/**
 * POST /api/dunesday/ask — the marathon planner's chat assistant.
 *
 * `auth: 'optional'`: the planner itself needs no account (the plan lives in
 * the browser), and gating only the chat behind a sign-in would make the page
 * feel half-locked. The cost story is therefore carried by the rate limit, in
 * its own bucket (it used to share the site's `'ai'` bucket) keyed per IP, and
 * by the site-wide caps above.
 *
 * Error shape: 429 when asked too fast (by this caller or everyone), 503 when no
 * key is configured, 502 when the upstream fails, all with a sentence the chat
 * window can show.
 */
export const route = apiRoute('/api/dunesday/ask', {
  POST: implement(
    askDunesdayApi,
    {
      auth: 'optional',
      rateLimit: { policy: 'ai', limit: 6, prefix: 'dunesday-ask' },
      body: dunesdayAskSchema,
    },
    async ({ body }) => {
      if (!isAITextConfigured()) {
        return Response.json(
          { error: 'The assistant is not configured right now.' },
          { status: 503 },
        );
      }

      const unit = await takeGlobalAiUnit(ASK_CAPS);
      if (!unit.allowed) {
        return Response.json(
          { error: 'Too many requests' },
          { status: 429, headers: { 'Retry-After': String(unit.retryAfter) } },
        );
      }

      let answer: string;
      try {
        answer = await answerDunesdayQuestion(body);
      } catch (cause) {
        console.error('[dunesday] assistant upstream failed:', cause);
        return Response.json(
          { error: 'The assistant is unreachable right now. Try again in a minute.' },
          { status: 502 },
        );
      }

      if (!answer) {
        return Response.json(
          { error: 'The assistant did not have an answer. Try rephrasing.' },
          { status: 502 },
        );
      }
      return Response.json({ answer });
    },
  ),
});
