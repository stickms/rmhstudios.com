/**
 * Global daily spend guard for AI image generation.
 *
 * A single row per UTC day holds the count of generations attempted that day.
 * Shared across the web process and the bot-worker process via the DB, so the
 * cap holds no matter who is generating. Fails closed: any DB error denies the
 * request rather than risk overspending the (small) xAI credit balance.
 */

import { prisma } from '@/lib/prisma.server';

const DEFAULT_DAILY_CAP = 50;

/** Resolved global daily cap (env `XAI_IMAGE_DAILY_CAP`, else 50). */
export function imageDailyCap(): number {
  const raw = Number(process.env.XAI_IMAGE_DAILY_CAP);
  return Number.isFinite(raw) && raw > 0 ? Math.floor(raw) : DEFAULT_DAILY_CAP;
}

/** UTC day key, e.g. "2026-06-22". */
export function todayKey(now: Date = new Date()): string {
  return now.toISOString().slice(0, 10);
}

/**
 * Atomically reserve one image-generation unit from today's global budget.
 * Returns true if the day was under cap (and a slot was reserved), false if at
 * or over cap. Fails closed (false) on any DB error.
 */
export async function tryConsumeImageBudget(): Promise<boolean> {
  return reserve(todayKey(), imageDailyCap());
}

/**
 * Per-member daily allowance for MEMBER-initiated generations (homes listing
 * photos), checked before the global budget above.
 *
 * The global cap is shared with the RMHark bot and the persona/avatar
 * generators, and the member routes were limited only per IP per minute, so a
 * single account could spend the whole day's cap in about two minutes and turn
 * AI images off for everyone until the next UTC day. The allowance lives in the
 * same table under its own key family (`user:<id>:<day>`, which sorts after
 * every date key; `readLoad` in lib/datacenter/compute.server.ts bounds its sum
 * to date keys), so it holds across processes with no new table.
 */
const DEFAULT_USER_DAILY_CAP = 5;

/** Resolved per-member daily cap (env `XAI_IMAGE_USER_DAILY_CAP`, else 5). */
export function userImageDailyCap(): number {
  const raw = Number(process.env.XAI_IMAGE_USER_DAILY_CAP);
  return Number.isFinite(raw) && raw > 0 ? Math.floor(raw) : DEFAULT_USER_DAILY_CAP;
}

/** The budget-row key for one member's day. Never a date key, so never part of the global sum. */
export function userBudgetKey(userId: string, now: Date = new Date()): string {
  return `user:${userId}:${todayKey(now)}`;
}

/** Reserve one generation from `userId`'s allowance for today. Fails closed, like the global budget. */
export function tryConsumeUserImageBudget(userId: string): Promise<boolean> {
  return reserve(userBudgetKey(userId), userImageDailyCap());
}

/**
 * Give back a unit reserved by {@link tryConsumeUserImageBudget} when the global
 * budget then refused, so a member is not charged for a generation that never
 * ran. Best effort: a failure here only costs the member one unit for the day.
 */
export async function releaseUserImageBudget(userId: string): Promise<void> {
  try {
    await prisma.imageGenBudget.updateMany({
      where: { day: userBudgetKey(userId), count: { gt: 0 } },
      data: { count: { decrement: 1 } },
    });
  } catch (err) {
    console.error('image budget release failed:', err);
  }
}

async function reserve(day: string, cap: number): Promise<boolean> {
  try {
    // Ensure today's row exists (no-op update if present)...
    await prisma.imageGenBudget.upsert({
      where: { day },
      create: { day, count: 0 },
      update: {},
    });
    // ...then conditionally increment ONLY while under cap. updateMany returns
    // the number of rows it changed: 1 => we were under cap and reserved a
    // slot; 0 => already at cap.
    const res = await prisma.imageGenBudget.updateMany({
      where: { day, count: { lt: cap } },
      data: { count: { increment: 1 } },
    });
    return res.count === 1;
  } catch (err) {
    console.error('image budget check failed (failing closed):', err);
    return false;
  }
}
