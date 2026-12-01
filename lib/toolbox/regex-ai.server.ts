/**
 * The regex builder's AI helper. Server-only: frames what the member typed as data, asks the
 * model for one pattern and checks the answer before the page sees it.
 */

import { assertAiBudget } from '@/lib/ai/budget.server';
import { isAiConfigured, runTaskJson } from '@/lib/ai/provider.server';
import { asData, systemFor, TOOLBOX_REGEX } from '@/lib/ai/prompts';
import { AppError } from '@/lib/errors/codes';
import { REGEX_AI_LIMITS, RegexAiAnswerError, parseRegexAiAnswer, type RegexAiAnswer } from './regex-ai';

export type RegexAiResult =
  | { ok: true; answer: RegexAiAnswer }
  | { ok: false; reason: 'unconfigured' | 'unusable' | 'failed' };

export async function askRegexAi(a: {
  userId: string;
  prompt: string;
  pattern?: string | undefined;
  sample?: string | undefined;
}): Promise<RegexAiResult> {
  if (!isAiConfigured()) return { ok: false, reason: 'unconfigured' };
  await assertAiBudget(a.userId);

  const sections = [`REQUEST:\n${asData(a.prompt.slice(0, REGEX_AI_LIMITS.prompt))}`];
  if (a.pattern?.trim()) sections.push(`CURRENT PATTERN:\n${asData(a.pattern.slice(0, REGEX_AI_LIMITS.pattern))}`);
  if (a.sample?.trim()) sections.push(`SAMPLE TEXT:\n${asData(a.sample.slice(0, REGEX_AI_LIMITS.sample))}`);

  try {
    const answer = await runTaskJson('concierge', systemFor(TOOLBOX_REGEX), sections.join('\n\n'), parseRegexAiAnswer, {
      userId: a.userId,
      promptId: TOOLBOX_REGEX.id,
      promptVer: TOOLBOX_REGEX.version,
      maxTokens: 500,
    });
    return { ok: true, answer };
  } catch (err) {
    if (err instanceof RegexAiAnswerError) return { ok: false, reason: 'unusable' };
    // A budget refusal is the caller's to see (402); anything else is the model being unavailable.
    if (err instanceof AppError && err.code !== 'AI_UNAVAILABLE') throw err;
    return { ok: false, reason: 'failed' };
  }
}
