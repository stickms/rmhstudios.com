/**
 * What the bingo card maker's AI helper sends and accepts. Shared by the browser and the server, so the limits and the
 * check on the model's answer are written once.
 *
 * The answer is never trusted: each square must be a short piece of text, repeats (of each other and of what the list
 * already holds) are dropped, and an answer with nothing left is an error.
 */

export const BINGO_AI_LIMITS = { topic: 300, title: 60, item: 60, minCount: 8, maxCount: 75, existing: 150 } as const;

export interface BingoAiAnswer {
  title: string;
  items: string[];
}

export class BingoAiAnswerError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'BingoAiAnswerError';
  }
}

/** One line of plain text: no line breaks, list numbering or wrapping quotes. */
function cleanItem(value: unknown): string {
  if (typeof value !== 'string') return '';
  return value
    .replace(/\s+/g, ' ')
    .trim()
    .replace(/^(?:[-*•]\s+|\d{1,3}[.)]\s+)/, '')
    .replace(/^"(.*)"$/, '$1')
    .trim();
}

export function parseBingoAiAnswer(value: unknown, count: number, existing: readonly string[] = []): BingoAiAnswer {
  const o = (value ?? {}) as Record<string, unknown>;
  if (!Array.isArray(o.items)) throw new BingoAiAnswerError('no items');
  const seen = new Set(existing.map((s) => s.toLocaleLowerCase()));
  const items: string[] = [];
  for (const raw of o.items) {
    const text = cleanItem(raw);
    const key = text.toLocaleLowerCase();
    if (!text || text.length > BINGO_AI_LIMITS.item || seen.has(key)) continue;
    seen.add(key);
    items.push(text);
    if (items.length === count) break;
  }
  if (items.length === 0) throw new BingoAiAnswerError('no usable items');
  return { title: cleanItem(o.title).slice(0, BINGO_AI_LIMITS.title), items };
}
