/**
 * The gate in front of every social XP grant (likes, follows, poll votes, comments, posts).
 *
 * Social actions used to pay XP on every transition: an unlike followed by a like paid the 5 XP again, an
 * unfollow/follow did too, and flipping a single-select poll between two options paid 3 XP per flip. `awardXp`
 * itself has no limit, season XP unlocks battle-pass tiers (coins and items), so a script toggling one like was an
 * XP faucet. Game XP has had a per-user throttle for a while (`recordGamePlay`); this is the social side of it.
 *
 * Two rules, both per user and both shared across processes through Redis (with the in-process limiter as the
 * fallback, like `recordGamePlay`):
 *
 * 1. **Once per target.** A grant that names a target (`like` of a post, `follow` of a member, `poll` voted on) pays
 *    once per {@link SOCIAL_XP_ONCE_WINDOW_MS}. Re-liking, re-following or re-voting inside the window pays nothing.
 *    The window is a bound on how long the key lives, not a promise: after it a re-like pays once more, which is
 *    noise next to the daily cap below.
 * 2. **A daily cap.** At most {@link SOCIAL_XP_DAILY_GRANTS} social grants per user per rolling day, whatever the
 *    targets. A member liking a hundred different posts in a day still earns from all of them; a script spreading a
 *    farm across thousands of targets stops there.
 *
 * The once-key is taken before the daily slot, so toggling a target that already paid never uses up the day.
 */
import { redisRateLimit } from '@/lib/redis.server';
import { rateLimit } from '@/lib/rate-limit';

/** How long a target that paid stays paid. */
export const SOCIAL_XP_ONCE_WINDOW_MS = 7 * 24 * 60 * 60 * 1000;
/** Social XP grants a member can earn in one rolling day. */
export const SOCIAL_XP_DAILY_GRANTS = 100;
const DAY_MS = 24 * 60 * 60 * 1000;

/** The thing a grant is for, when a grant must not repeat for it. */
export interface SocialXpTarget {
  kind: 'like' | 'follow' | 'poll';
  targetId: string;
}

async function take(subject: string, prefix: string, limit: number, windowMs: number): Promise<boolean> {
  const distributed = await redisRateLimit(`${prefix}:${subject}`, limit, windowMs);
  const limiter = distributed ?? rateLimit(subject, { limit, windowMs, prefix, applyMultiplier: false });
  return limiter.allowed;
}

/**
 * May `userId` be paid social XP now (for `once`, when given)? Consumes the allowance when it answers true.
 */
export async function claimSocialXp(userId: string, once?: SocialXpTarget): Promise<boolean> {
  if (once && !(await take(`${once.kind}:${userId}:${once.targetId}`, 'social-xp-once', 1, SOCIAL_XP_ONCE_WINDOW_MS))) {
    return false;
  }
  return take(userId, 'social-xp-day', SOCIAL_XP_DAILY_GRANTS, DAY_MS);
}
