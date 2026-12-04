/**
 * Sheet-music import, server side: meters a page, asks the vision model for ONE part as score JSON, validates it
 * against the score schema (one retry with the validation errors), and reports the member's monthly page quota.
 * Nothing is stored here: the member previews the result and the song is saved only on Approve.
 *
 * A "page" is one request (its strips go in one model call), counted by the ledger rows with prompt id
 * `music-import`; a retry after invalid output is logged as `music-import-retry`, so it costs the budget but not
 * a page. Admins have no page cap and skip the money budget.
 */
import { assertAiBudget } from '@/lib/ai/budget.server';
import { isAiConfigured, jsonFromModelText, runTask } from '@/lib/ai/provider.server';
import { getUserTier } from '@/lib/entitlements';
import type { Tier } from '@/lib/entitlements/tiers';
import { AppError } from '@/lib/errors/codes';
import { prisma } from '@/lib/prisma.server';
import { scoreDocSchema, type ScoreDoc } from '@/lib/rmhmusic/score/schema';
import type { z } from 'zod';
import type { ImportQuota, ImportResult, importPageBody } from './import-schema';
import { IMPORT_PROMPT_ID, IMPORT_PROMPT_VER, IMPORT_RETRY_PROMPT_ID, IMPORT_SYSTEM, importUser } from './prompt';

/** Pages a member can import per calendar month, by tier. Real cost is checked against DeepSeek's bill. */
export const PAGE_CAPS: Record<Tier, number> = { free: 3, starter: 15, pro: 60, enterprise: 200 };

async function isAdmin(userId: string): Promise<boolean> {
  const u = await prisma.user.findUnique({ where: { id: userId }, select: { isAdmin: true } });
  return u?.isAdmin === true;
}

export async function importQuota(userId: string): Promise<ImportQuota> {
  const [admin, tier, used] = await Promise.all([
    isAdmin(userId),
    getUserTier(userId),
    prisma.$queryRaw<{ n: bigint }[]>`
      SELECT COUNT(*)::bigint AS n FROM ai_usage
      WHERE "userId" = ${userId} AND task = 'music-import' AND "promptId" = ${IMPORT_PROMPT_ID}
        AND ok = true AND "createdAt" >= date_trunc('month', now())`,
  ]);
  const n = Number(used[0]?.n ?? 0);
  if (admin) return { used: n, limit: null, left: null };
  const limit = PAGE_CAPS[tier];
  return { used: n, limit, left: Math.max(0, limit - n) };
}

function issues(error: z.ZodError): string[] {
  return error.issues.slice(0, 8).map((i) => `${i.path.join('.') || 'score'}: ${i.message}`);
}

/** Read a model reply into a score, or the problems with it. */
export function readReply(
  raw: string,
): { ok: true; doc: ScoreDoc; warnings: string[] } | { ok: false; errors: string[] } {
  let parsed: unknown;
  try {
    parsed = jsonFromModelText(raw);
  } catch {
    return { ok: false, errors: ['The answer was not a JSON object.'] };
  }
  const obj = (parsed ?? {}) as { score?: unknown; warnings?: unknown };
  const r = scoreDocSchema.safeParse(obj.score);
  if (!r.success) return { ok: false, errors: issues(r.error) };
  const warnings = Array.isArray(obj.warnings)
    ? obj.warnings
        .filter((w): w is string => typeof w === 'string')
        .map((w) => w.slice(0, 200))
        .slice(0, 10)
    : [];
  return { ok: true, doc: r.data, warnings };
}

export async function importPage(userId: string, body: z.infer<typeof importPageBody>): Promise<ImportResult> {
  if (!isAiConfigured()) throw new AppError('AI_UNAVAILABLE');
  const quota = await importQuota(userId);
  if (quota.left !== null && quota.left <= 0)
    throw new AppError('AI_BUDGET_EXCEEDED', { limit: quota.limit ?? 0, spent: quota.used });
  if (quota.limit !== null) await assertAiBudget(userId);

  const base = { instrument: body.instrument, strips: body.strips.length, note: body.note, previous: body.previous };
  const opts = { userId, images: body.strips, json: true, timeoutMs: 90_000, maxRetries: 0 } as const;
  let raw = await runTask('music-import', IMPORT_SYSTEM, importUser(base), {
    ...opts,
    promptId: IMPORT_PROMPT_ID,
    promptVer: IMPORT_PROMPT_VER,
  });
  let read = readReply(raw);
  if (!read.ok) {
    raw = await runTask('music-import', IMPORT_SYSTEM, importUser({ ...base, errors: read.errors }), {
      ...opts,
      promptId: IMPORT_RETRY_PROMPT_ID,
      promptVer: IMPORT_PROMPT_VER,
    });
    read = readReply(raw);
  }
  if (!read.ok) throw new AppError('AI_UNAVAILABLE');
  const after =
    quota.limit === null ? quota : { ...quota, used: quota.used + 1, left: Math.max(0, quota.limit - quota.used - 1) };
  return { doc: read.doc, warnings: read.warnings, quota: after };
}
