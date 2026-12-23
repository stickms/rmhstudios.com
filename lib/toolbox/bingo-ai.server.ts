/**
 * The bingo card maker's AI helper. Server-only: frames what the member typed as data, asks the model for squares and
 * checks the answer before the page sees it.
 */

import { assertAiBudget } from '@/lib/ai/budget.server';
import { isAiConfigured, runTaskJson } from '@/lib/ai/provider.server';
import { asData, systemFor, TOOLBOX_BINGO } from '@/lib/ai/prompts';
import { AppError } from '@/lib/errors/codes';
import { BINGO_AI_LIMITS, BingoAiAnswerError, parseBingoAiAnswer, type BingoAiAnswer } from './bingo-ai';

export type BingoAiResult =
  | { ok: true; answer: BingoAiAnswer }
  | { ok: false; reason: 'unconfigured' | 'unusable' | 'failed' };

export async function askBingoAi(a: {
  userId: string;
  topic: string;
  count: number;
  existing?: string[] | undefined;
}): Promise<BingoAiResult> {
  if (!isAiConfigured()) return { ok: false, reason: 'unconfigured' };
  await assertAiBudget(a.userId);

  const existing = (a.existing ?? []).slice(0, BINGO_AI_LIMITS.existing);
  const sections = [`COUNT: ${a.count}`, `TOPIC:\n${asData(a.topic.slice(0, BINGO_AI_LIMITS.topic))}`];
  if (existing.length) sections.push(`ALREADY ON THE LIST:\n${asData(existing.join('\n'))}`);

  try {
    const answer = await runTaskJson(
      'concierge',
      systemFor(TOOLBOX_BINGO),
      sections.join('\n\n'),
      (value) => parseBingoAiAnswer(value, a.count, existing),
      {
        userId: a.userId,
        promptId: TOOLBOX_BINGO.id,
        promptVer: TOOLBOX_BINGO.version,
        // 75 squares of a few words, in a script that takes several tokens a word, plus the JSON around them.
        maxTokens: 2_500,
        temperature: 0.8,
      },
    );
    return { ok: true, answer };
  } catch (err) {
    if (err instanceof BingoAiAnswerError) return { ok: false, reason: 'unusable' };
    // A budget refusal is the caller's to see (402); anything else is the model being unavailable.
    if (err instanceof AppError && err.code !== 'AI_UNAVAILABLE') throw err;
    return { ok: false, reason: 'failed' };
  }
}
