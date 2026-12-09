import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { prisma } from '@/lib/prisma.server';
import { rateLimit } from '@/lib/rate-limit';
import { redisRateLimit } from '@/lib/redis.server';
import { generateChapter, scribeChapter } from '@/lib/versecraft/gen/generate.server';
import { normalizeSeed } from '@/lib/versecraft/gen/rng';
import { z } from 'zod';
import type {
  GeneratedWorld,
  GenChapter,
  ChapterBeat,
  LedgerEntry,
} from '@/lib/versecraft/gen/world-types';

/**
 * The request. Typed and bounded here so a malformed field is a 400, not a throw; `beat` and `ledger` keep their
 * loose shapes (the prompt builder reads them) and `opening` is parsed and sanitized by `generateChapter`.
 */
const chapterRequestBody = z.object({
  seed: z.string().max(200).optional(),
  index: z.number().finite().optional(),
  choicePathHash: z.string().max(64).optional(),
  beat: z.custom<ChapterBeat>((v) => typeof v === 'object' && v !== null && !Array.isArray(v)).optional(),
  ledger: z.array(z.custom<LedgerEntry>((v) => typeof v === 'object' && v !== null)).optional(),
  context: z.string().optional(),
  opening: z.unknown().optional(),
});

/**
 * Seed + index + choicePathHash → generated chapter, cached per that triple so a
 * player's choice-divergent prose is reproducible. The chapter's ledger entry
 * (scribe distillation) is generated once and persisted alongside the prose, and
 * returned so the client can feed it forward. The request may include a streamed
 * `opening` scene (from the world route's fast first paint) to continue from.
 *
 * The cache is shared by everyone on a seed and path, and the first write wins, so
 * nothing a client sends may land in it verbatim. An opening is honoured only where
 * the client really streams one (chapter 0, the empty path: the world route's first
 * paint), and it is sanitized like a model scene before it is used.
 */
export const route = apiRoute('/api/versecraft/chapter', {
  POST: defineHandler(
    {
      auth: 'required',
      body: chapterRequestBody,
      maxBodyBytes: 128_000,
      invalid: () => Response.json({ error: 'Invalid request' }, { status: 400 }),
    },
    async ({ session, body }) => {
      // Paid LLM (2 calls/chapter, the most expensive route): distributed
      // per-user + global quota, mirroring /api/vibe/ai. Fail closed in
      // production when the shared limiter is unavailable.
      const userId = session.user.id;
      const distributed = await redisRateLimit(`versecraft-chapter:user:${userId}`, 15, 60_000);
      if (!distributed && process.env.NODE_ENV === 'production') {
        return Response.json(
          { error: 'AI service is temporarily unavailable.' },
          { status: 503, headers: { 'Retry-After': '60' } },
        );
      }
      const local =
        distributed ??
        rateLimit(userId, { limit: 15, windowMs: 60_000, prefix: 'versecraft-chapter' });
      // Both global buckets are consumed regardless of the other's verdict (the
      // check below reads them together), so they go out in parallel rather
      // than as two serial Redis round-trips ahead of any real work.
      const [globalMinute, globalDay] = await Promise.all([
        redisRateLimit('versecraft-ai:global:minute', 300, 60_000),
        redisRateLimit(
          'versecraft-ai:global:day',
          Number(process.env.VERSECRAFT_AI_DAILY_CAP ?? 5_000),
          86_400_000,
        ),
      ]);
      if (!local.allowed || globalMinute?.allowed === false || globalDay?.allowed === false) {
        const retryAfter = Math.max(
          local.retryAfter,
          globalMinute?.retryAfter ?? 0,
          globalDay?.retryAfter ?? 0,
        );
        return Response.json(
          { error: 'Too many requests' },
          { status: 429, headers: { 'Retry-After': String(retryAfter) } },
        );
      }

      const seed = normalizeSeed(body.seed ?? '');
      const index = Math.max(0, Math.min(200, Math.floor(body.index ?? 0)));
      if (!seed) return Response.json({ error: 'Missing seed' }, { status: 400 });
      const choicePathHash = (body.choicePathHash ?? '').slice(0, 16);
      const beat = body.beat;
      const ledger = Array.isArray(body.ledger) ? body.ledger.slice(0, 30) : [];
      const context = (body.context ?? '').slice(0, 2000);

      // A cached full chapter for this exact path always wins.
      const cached = await prisma.versecraftGenChapter.findUnique({
        where: { seed_index_choicePathHash: { seed, index, choicePathHash } },
      });
      if (cached) {
        return Response.json({
          chapter: cached.content,
          ledgerEntry: cached.ledger ?? null,
          partial: false,
          cached: true,
        });
      }

      const worldRow = await prisma.versecraftWorld.findUnique({ where: { seed } });
      if (!worldRow)
        return Response.json({ error: 'Unknown seed — create the world first' }, { status: 404 });
      const world = worldRow.world as unknown as GeneratedWorld;

      // Full chapter (optionally continuing from a streamed opening scene). Only the
      // first chapter on the empty path is ever streamed; anywhere else an opening is
      // someone writing a branch's canonical prose, and is ignored.
      const opening = index === 0 && choicePathHash === '' ? (body.opening ?? null) : null;
      const chapter = await generateChapter(world, index, {
        beat,
        ledger,
        context,
        opening,
      });
      const ledgerEntry = await scribeChapter(world, chapter);
      await persistChapter(seed, index, choicePathHash, chapter, ledgerEntry);
      return Response.json({ chapter, ledgerEntry, partial: false });
    },
  ),
});

async function persistChapter(
  seed: string,
  index: number,
  choicePathHash: string,
  chapter: GenChapter,
  ledgerEntry: LedgerEntry,
): Promise<void> {
  await prisma.versecraftGenChapter.upsert({
    where: { seed_index_choicePathHash: { seed, index, choicePathHash } },
    create: {
      seed,
      index,
      choicePathHash,
      source: chapter.source,
      content: chapter as unknown as object,
      ledger: ledgerEntry as unknown as object,
    },
    update: {},
  });
}
