/**
 * The shared half of the post and comment translation routes (`/api/rmharks/$id/translate`,
 * `/api/comments/$commentId/translate`). Server-only.
 *
 * Both routes are open to signed-out visitors and call the model, so each had its own per-process, exact-address
 * limit and a per-process memo keyed by the post or comment id. Thirty-two languages over every public post and
 * comment made nearly every request a miss, and nothing bounded the total. Now:
 *
 * - one limit for both routes (`TRANSLATE_RATE_LIMIT`, passed to the wrapper): Redis-backed, IPv6 grouped by /64,
 *   per member when signed in, and shared, so alternating the two endpoints does not double it;
 * - a site-wide per-minute and per-day ceiling on model calls (`takeGlobalAiUnit`), taken only on a cache miss;
 * - a member's translations count against their monthly AI budget (`assertAiBudget`, `withAiUser`);
 * - the memo is `cached()` (L1 + Redis), keyed by language and a hash of the text alone, so a translation is paid
 *   for once site-wide, across processes, whichever post or comment carries the text.
 *
 * The routes still check, fresh on every request, that the viewer may read the text before calling this.
 */
import { createHash } from 'node:crypto';
import type { RateLimitSpec } from '@/lib/api/handler.server';
import { cached } from '@/lib/cached.server';
import { envCap, takeGlobalAiUnit, type GlobalAiCaps } from '@/lib/ai/global-cap.server';
import { assertAiBudget } from '@/lib/ai/budget.server';
import { withAiUser } from '@/lib/ai/metered-fetch.server';
import { translateText } from '@/lib/ai/text.server';

/** The languages a translation may be asked for. */
export const TRANSLATE_LANGS: ReadonlySet<string> = new Set([
  'English',
  'Spanish',
  'French',
  'German',
  'Portuguese',
  'Italian',
  'Dutch',
  'Japanese',
  'Korean',
  'Chinese',
  'Russian',
  'Arabic',
  'Hindi',
  'Turkish',
  'Polish',
  'Indonesian',
  'Vietnamese',
  'Urdu',
  'Bengali',
  'Punjabi',
  'Tamil',
  'Telugu',
  'Marathi',
  'Persian',
  'Thai',
  'Ukrainian',
  'Filipino',
  'Malay',
  'Romanian',
  'Greek',
  'Czech',
  'Swedish',
]);

/** One bucket for both translation routes, so a caller cannot double their rate by alternating them. */
export const TRANSLATE_RATE_LIMIT: RateLimitSpec = { policy: 'ai', limit: 20, windowMs: 60_000, prefix: 'translate' };

const TRANSLATE_CAPS: GlobalAiCaps = {
  prefix: 'translate',
  perMinute: envCap('TRANSLATE_PER_MINUTE', 60),
  perDay: envCap('TRANSLATE_DAILY_CAP', 3000),
};

/** A translation of a given text does not change: keep it a day. */
const TTL_MS = 24 * 60 * 60 * 1000;

type Stored = { text: string } | { busy: number };

export type TranslateOutcome = { kind: 'text'; text: string; cached: boolean } | { kind: 'busy'; retryAfter: number };

/**
 * Translate `content` into `to` (one of {@link TRANSLATE_LANGS}) for `userId` (null when signed out). Throws
 * `AI_BUDGET_EXCEEDED` for a member whose month is spent; answers `busy` when the site-wide ceiling is reached.
 */
export async function translateShared(content: string, to: string, userId: string | null): Promise<TranslateOutcome> {
  await assertAiBudget(userId);
  const key = `translate:${to}:${createHash('sha256').update(content).digest('base64url')}`;
  let fresh = false;
  const stored = await cached<Stored>(
    key,
    TTL_MS,
    async () => {
      fresh = true;
      const unit = await takeGlobalAiUnit(TRANSLATE_CAPS);
      if (!unit.allowed) return { busy: unit.retryAfter };
      const text = userId
        ? await withAiUser(userId, () => translateText(content, to))
        : await translateText(content, to);
      return { text };
    },
    // Only a written translation is kept: a busy answer or an empty reply is asked again next time.
    { shouldCache: (v) => 'text' in (v as Stored) && !!(v as { text: string }).text },
  );
  if ('busy' in stored) return { kind: 'busy', retryAfter: stored.busy };
  return { kind: 'text', text: stored.text, cached: !fresh };
}
