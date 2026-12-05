/**
 * A reply to the day's question counts as the day's streak check-in.
 *
 * `checkIn` is idempotent within a UTC day (it books the day atomically), so a member who already checked in gets
 * nothing extra and a second reply is a no-op. Best-effort: a streak hiccup must never fail a reply that was
 * already created. A module of its own so the comment path can import it without the question's read side.
 */

import { checkIn } from '@/lib/streak.server';

export async function afterQotdAnswer(userId: string): Promise<void> {
  try {
    await checkIn(userId);
  } catch (e) {
    console.error('[qotd] streak check-in failed:', (e as Error)?.message);
  }
}
