/**
 * POST /api/toolbox/bingo-ai — write the squares for a bingo card from a topic, for the Toolbox bingo card maker.
 * Signed in, rate limited and budgeted like every AI call on the site.
 */

import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { apiError } from '@/lib/api/handler.server';
import { bingoAiApi } from '@/lib/toolbox/bingo-ai.contract';
import { BINGO_AI_LIMITS } from '@/lib/toolbox/bingo-ai';
import { askBingoAi } from '@/lib/toolbox/bingo-ai.server';

const schema = z.object({
  topic: z.string().trim().min(3).max(BINGO_AI_LIMITS.topic),
  count: z.number().int().min(BINGO_AI_LIMITS.minCount).max(BINGO_AI_LIMITS.maxCount),
  existing: z.array(z.string().max(BINGO_AI_LIMITS.item)).max(BINGO_AI_LIMITS.existing).optional(),
});

export const route = apiRoute('/api/toolbox/bingo-ai', {
  POST: implement(bingoAiApi, { rateLimit: 'ai', body: schema }, async ({ userId, body }) => {
    const result = await askBingoAi({ userId, ...body });
    if (result.ok) return result.answer;
    if (result.reason === 'unusable') return apiError('The AI did not return usable squares. Try rewording.', 502);
    return apiError('AI is unavailable', 503);
  }),
});
