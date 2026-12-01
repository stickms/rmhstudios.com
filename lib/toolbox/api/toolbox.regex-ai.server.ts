/**
 * POST /api/toolbox/regex-ai — turn a plain-English description into a regular expression for the
 * Toolbox regex builder. Signed in, rate limited and budgeted like every AI call on the site.
 */

import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { apiError } from '@/lib/api/handler.server';
import { regexAiApi } from '@/lib/toolbox/regex-ai.contract';
import { REGEX_AI_LIMITS } from '@/lib/toolbox/regex-ai';
import { askRegexAi } from '@/lib/toolbox/regex-ai.server';

const schema = z.object({
  prompt: z.string().trim().min(3).max(REGEX_AI_LIMITS.prompt),
  pattern: z.string().max(REGEX_AI_LIMITS.pattern).optional(),
  sample: z.string().max(REGEX_AI_LIMITS.sample).optional(),
});

export const route = apiRoute('/api/toolbox/regex-ai', {
  POST: implement(regexAiApi, { rateLimit: 'ai', body: schema }, async ({ userId, body }) => {
    const result = await askRegexAi({ userId, ...body });
    if (result.ok) return result.answer;
    if (result.reason === 'unconfigured') return apiError('AI is unavailable', 503);
    if (result.reason === 'unusable') return apiError('The AI did not return a usable pattern. Try rewording.', 502);
    return apiError('AI is unavailable', 503);
  }),
});
