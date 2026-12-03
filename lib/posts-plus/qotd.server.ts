/**
 * X4 · Question of the day — server side.
 *
 * One prompt per UTC day. The admin queue (`qotd_prompt` rows with no `dayKey`)
 * is drained oldest-first as days are first read; an admin may also pin a prompt
 * to a specific future day. When there is nothing for a day the built-in rotation
 * answers (lib/posts-plus/qotd-builtin.ts), so the card never goes dark.
 *
 * The day's question is one real post by the Question of the Day account
 * (`qotd_thread`, made the first time the day is read), so an answer is an
 * ordinary reply to it. A day from before that existed keeps its old answers
 * (`qotd_answer`, which were separate posts): they are copied in as replies at
 * the moment its post is made. Replying counts as the day's streak check-in
 * (./qotd-checkin.server.ts, called from the comment path).
 */

import { Prisma } from '@prisma/client';
import { prisma } from '@/lib/prisma.server';
import { cached, invalidateCachedPrefix } from '@/lib/cached.server';
import { MAX_COMMENT_LENGTH } from '@/lib/rmhark-limits';
import { SITE_URL } from '@/lib/seo';
import { builtinPromptFor } from './qotd-builtin';
import { QOTD_POST_KIND, QOTD_USER_HANDLE, QOTD_USER_ID, qotdThreadHref } from './qotd-thread';
import { QOTD_ARCHIVE_DAYS, DAY_MS, isValidDayKey, utcDayKey } from './constants';

export interface QotdPromptView {
  dayKey: string;
  text: string;
  source: 'curated' | 'builtin';
}

const PROMPT_CACHE_MS = 60_000;

function isUniqueViolation(e: unknown): boolean {
  return e instanceof Prisma.PrismaClientKnownRequestError && e.code === 'P2002';
}

/**
 * The prompt for a day. For *today* this also claims the oldest queued prompt if
 * the day has none yet; for any other day it only reads (a past day nobody opened
 * stays on the built-in rotation, a future day shows only what an admin pinned).
 */
export async function getPromptForDay(dayKey: string): Promise<QotdPromptView> {
  const existing = await prisma.qotdPrompt.findUnique({
    where: { dayKey },
    select: { text: true },
  });
  if (existing) return { dayKey, text: existing.text, source: 'curated' };

  if (dayKey === utcDayKey()) {
    for (let attempt = 0; attempt < 3; attempt++) {
      const next = await prisma.qotdPrompt.findFirst({
        where: { dayKey: null },
        orderBy: [{ createdAt: 'asc' }, { id: 'asc' }],
        select: { id: true, text: true },
      });
      if (!next) break;
      try {
        // Conditional claim: two web workers racing for the same queue head both
        // run this; only one flips the row, the other loops and re-reads.
        const claimed = await prisma.qotdPrompt.updateMany({
          where: { id: next.id, dayKey: null },
          data: { dayKey },
        });
        if (claimed.count === 1) return { dayKey, text: next.text, source: 'curated' };
      } catch (e) {
        // Someone else stamped a different prompt for this day first.
        if (!isUniqueViolation(e)) throw e;
        const won = await prisma.qotdPrompt.findUnique({
          where: { dayKey },
          select: { text: true },
        });
        if (won) return { dayKey, text: won.text, source: 'curated' };
      }
    }
  }
  return { dayKey, text: builtinPromptFor(dayKey), source: 'builtin' };
}

/* ------------------------------ the account ------------------------------ */

let qotdUser: Promise<{ id: string; handle: string | null }> | null = null;

/**
 * The Question of the Day account, made on first use. A fixed id, so every process and every deploy finds the same
 * one. It is not a bot-worker account (`isBot` stays false) and nobody signs in to it.
 */
function ensureQotdUser(): Promise<{ id: string; handle: string | null }> {
  qotdUser ??= (async () => {
    const select = { id: true, handle: true } as const;
    const existing = await prisma.user.findUnique({ where: { id: QOTD_USER_ID }, select });
    if (existing) return existing;
    // A person who already holds the handle keeps it; the account is then reached by its id.
    const taken = await prisma.user.findUnique({ where: { handle: QOTD_USER_HANDLE }, select: { id: true } });
    try {
      return await prisma.user.create({
        data: {
          id: QOTD_USER_ID,
          name: 'Question of the Day',
          handle: taken ? null : QOTD_USER_HANDLE,
          isVerified: true,
          profile: { create: { bio: 'One question a day, and everyone’s answers. rmhstudios.com/qotd' } },
        },
        select,
      });
    } catch (err) {
      // Another process made it first.
      const again = await prisma.user.findUnique({ where: { id: QOTD_USER_ID }, select });
      if (again) return again;
      throw err;
    }
  })().catch((err: unknown) => {
    qotdUser = null;
    throw err;
  });
  return qotdUser;
}

/* ------------------------------ the day's post --------------------------- */

/** A day's question as a post: where to read and answer it, and how many answers it has. */
export interface QotdThreadView extends QotdPromptView {
  postId: string;
  href: string;
  answerCount: number;
}

async function findThread(dayKey: string): Promise<{ postId: string; href: string; answerCount: number } | null> {
  const row = await prisma.qotdThread.findUnique({
    where: { dayKey },
    select: { postId: true, post: { select: { commentCount: true, user: { select: { handle: true } } } } },
  });
  if (!row) return null;
  return {
    postId: row.postId,
    href: qotdThreadHref(row.post.user.handle, row.postId),
    answerCount: row.post.commentCount,
  };
}

/**
 * Copy the day's old answers (separate posts, before the question was a post) in as replies, oldest first, under
 * their authors and at their times. Only public, live, unexpired ones; the posts themselves stay where they were,
 * so their likes and replies are not lost. A reply is text only: an answer with a picture, a GIF or a poll gets a
 * link to the original post after its text. Returns how many were copied. Inside the transaction that makes the post.
 */
async function copyLegacyAnswers(tx: Prisma.TransactionClient, dayKey: string, postId: string): Promise<number> {
  const now = new Date();
  const legacy = await tx.qotdAnswer.findMany({
    where: {
      dayKey,
      post: { deletedAt: null, audience: 'PUBLIC', OR: [{ expiresAt: null }, { expiresAt: { gt: now } }] },
    },
    orderBy: [{ createdAt: 'asc' }, { postId: 'asc' }],
    take: 5000,
    select: {
      userId: true,
      createdAt: true,
      post: {
        select: {
          id: true,
          content: true,
          gifUrl: true,
          imageUrls: true,
          poll: { select: { id: true } },
          user: { select: { handle: true } },
        },
      },
    },
  });
  if (legacy.length === 0) return 0;
  await tx.rMHarkComment.createMany({
    data: legacy.map((a) => {
      const text = a.post.content.trim();
      const extras = a.post.imageUrls.length > 0 || Boolean(a.post.gifUrl) || Boolean(a.post.poll);
      const link = `${SITE_URL}/u/${a.post.user.handle || a.userId}/post/${a.post.id}`;
      // The link goes last and whole: the text gives way to it.
      const content = extras || !text
        ? `${text.slice(0, MAX_COMMENT_LENGTH - link.length - 2)}\n\n${link}`.trim()
        : text.slice(0, MAX_COMMENT_LENGTH);
      return { rmheetId: postId, userId: a.userId, content, createdAt: a.createdAt };
    }),
  });
  return legacy.length;
}

/**
 * The day's question post, made now if it has none. Only for today and the days of the archive (callers check).
 * One transaction makes the post, claims the day (`qotd_thread.dayKey` is the primary key, so a request that loses a
 * race rolls its post back and reads the winner's) and copies a past day's old answers in.
 */
export async function ensureThread(dayKey: string): Promise<QotdThreadView> {
  const prompt = await getPromptForDay(dayKey);
  const existing = await findThread(dayKey);
  if (existing) return { ...prompt, ...existing };

  const user = await ensureQotdUser();
  const isToday = dayKey === utcDayKey();
  try {
    const made = await prisma.$transaction(
      async (tx) => {
        const post = await tx.rMHark.create({
          data: {
            userId: user.id,
            content: prompt.text,
            kind: QOTD_POST_KIND,
            audience: 'PUBLIC',
            // A past day's question sits at its own day, so its replies read after it.
            ...(isToday ? {} : { createdAt: new Date(`${dayKey}T00:00:00Z`) }),
          },
          select: { id: true },
        });
        await tx.qotdThread.create({ data: { dayKey, postId: post.id } });
        const copied = await copyLegacyAnswers(tx, dayKey, post.id);
        if (copied > 0) await tx.rMHark.update({ where: { id: post.id }, data: { commentCount: copied } });
        return { postId: post.id, answerCount: copied };
      },
      { timeout: 30_000, maxWait: 10_000 },
    );
    void invalidateCachedPrefix('qotd:');
    return { ...prompt, postId: made.postId, answerCount: made.answerCount, href: qotdThreadHref(user.handle, made.postId) };
  } catch (e) {
    if (!isUniqueViolation(e)) throw e;
    const winner = await findThread(dayKey);
    if (!winner) throw e;
    return { ...prompt, ...winner };
  }
}

export interface QotdToday extends QotdThreadView {
  /** How many replies the viewer has already posted to it (0 when signed out). */
  myAnswers: number;
}

/** Today's question post (cached 60s) + the viewer's own reply count (one indexed count). */
export async function getToday(viewerId: string | null): Promise<QotdToday> {
  const dayKey = utcDayKey();
  const base = await cached(`qotd:today:${dayKey}`, PROMPT_CACHE_MS, () => ensureThread(dayKey), { l2: false });
  const myAnswers = viewerId
    ? await prisma.rMHarkComment.count({ where: { rmheetId: base.postId, userId: viewerId, deletedAt: null } })
    : 0;
  return { ...base, myAnswers };
}

/** One day's question post: today or a day inside the archive window; null outside it. */
export async function getThread(dayKey: string): Promise<QotdThreadView | null> {
  if (dayKey === utcDayKey()) return ensureThread(dayKey);
  if (!(await getArchivedPrompt(dayKey))) return null;
  return ensureThread(dayKey);
}

/* ------------------------------ archive ---------------------------------- */

export interface QotdArchiveRow extends QotdPromptView {
  answerCount: number;
}

/**
 * Today's and the last `QOTD_ARCHIVE_DAYS - 1` days' prompts with answer counts.
 * Bounded queries (curated rows, the day posts' reply counts, and the old
 * answer counts for days whose post is not made yet) - days with no curated
 * row resolve to the built-in rotation without a query.
 */
export async function listArchive(): Promise<QotdArchiveRow[]> {
  const cacheKey = `qotd:archive:${utcDayKey()}`;
  return cached(
    cacheKey,
    PROMPT_CACHE_MS,
    async () => {
      const today = utcDayKey();
      // Make sure today's question post exists before reading the window.
      await ensureThread(today);
      const keys: string[] = [];
      const startMs = Date.parse(`${today}T00:00:00Z`);
      for (let i = 0; i < QOTD_ARCHIVE_DAYS; i++)
        keys.push(utcDayKey(new Date(startMs - i * DAY_MS)));

      const [curated, threads, legacy] = await Promise.all([
        prisma.qotdPrompt.findMany({
          where: { dayKey: { in: keys } },
          select: { dayKey: true, text: true },
        }),
        prisma.qotdThread.findMany({
          where: { dayKey: { in: keys } },
          select: { dayKey: true, post: { select: { commentCount: true } } },
        }),
        prisma.qotdAnswer.groupBy({
          by: ['dayKey'],
          where: { dayKey: { in: keys } },
          _count: { _all: true },
        }),
      ]);
      const curatedBy = new Map(curated.map((c) => [c.dayKey as string, c.text]));
      const threadBy = new Map(threads.map((t) => [t.dayKey, t.post.commentCount]));
      const legacyBy = new Map(legacy.map((c) => [c.dayKey, c._count._all]));
      return keys.map<QotdArchiveRow>((dayKey) => {
        const text = curatedBy.get(dayKey);
        return {
          dayKey,
          text: text ?? builtinPromptFor(dayKey),
          source: text ? 'curated' : 'builtin',
          answerCount: threadBy.get(dayKey) ?? legacyBy.get(dayKey) ?? 0,
        };
      });
    },
    { l2: false },
  );
}

/** Prompt text for one archived day (any valid day inside the archive window). */
export async function getArchivedPrompt(dayKey: string): Promise<QotdPromptView | null> {
  if (!isValidDayKey(dayKey)) return null;
  const today = utcDayKey();
  if (dayKey > today) return null;
  const ageDays = Math.floor(
    (Date.parse(`${today}T00:00:00Z`) - Date.parse(`${dayKey}T00:00:00Z`)) / DAY_MS,
  );
  if (ageDays >= QOTD_ARCHIVE_DAYS) return null;
  return getPromptForDay(dayKey);
}

/* --------------------------------- admin --------------------------------- */

export interface AdminQotdRow {
  id: string;
  text: string;
  dayKey: string | null;
  createdAt: string;
}

/** The admin view: pinned/future + queued prompts, plus the most recent used ones. */
export async function adminList(): Promise<{
  queue: AdminQotdRow[];
  recent: AdminQotdRow[];
  today: QotdPromptView;
}> {
  const today = utcDayKey();
  const [queue, upcoming, recent, todayPrompt] = await Promise.all([
    prisma.qotdPrompt.findMany({
      where: { dayKey: null },
      orderBy: [{ createdAt: 'asc' }, { id: 'asc' }],
      take: 100,
    }),
    prisma.qotdPrompt.findMany({
      where: { dayKey: { gt: today } },
      orderBy: { dayKey: 'asc' },
      take: 100,
    }),
    prisma.qotdPrompt.findMany({
      where: { dayKey: { lte: today } },
      orderBy: { dayKey: 'desc' },
      take: 14,
    }),
    getPromptForDay(today),
  ]);
  const view = (r: (typeof queue)[number]): AdminQotdRow => ({
    id: r.id,
    text: r.text,
    dayKey: r.dayKey,
    createdAt: r.createdAt.toISOString(),
  });
  return { queue: [...upcoming, ...queue].map(view), recent: recent.map(view), today: todayPrompt };
}

export type AdminQotdResult =
  { ok: true; id: string } | { ok: false; status: number; error: string };

export async function adminAdd(
  adminId: string,
  input: { text: string; dayKey?: string },
): Promise<AdminQotdResult> {
  if (input.dayKey) {
    if (!isValidDayKey(input.dayKey)) return { ok: false, status: 400, error: 'Invalid date' };
    if (input.dayKey < utcDayKey()) {
      return { ok: false, status: 400, error: 'Pick today or a future day' };
    }
    const taken = await prisma.qotdPrompt.findUnique({
      where: { dayKey: input.dayKey },
      select: { id: true },
    });
    if (taken) return { ok: false, status: 409, error: 'That day already has a prompt' };
  }
  const queued = await prisma.qotdPrompt.count({ where: { dayKey: null } });
  if (queued >= 365) return { ok: false, status: 400, error: 'The queue is full' };
  try {
    const row = await prisma.qotdPrompt.create({
      data: { text: input.text.trim(), dayKey: input.dayKey ?? null, createdById: adminId },
      select: { id: true },
    });
    void invalidateCachedPrefix('qotd:');
    return { ok: true, id: row.id };
  } catch (e) {
    if (isUniqueViolation(e))
      return { ok: false, status: 409, error: 'That day already has a prompt' };
    throw e;
  }
}

/**
 * Remove a prompt that has not run yet. A prompt whose day has arrived carries
 * answers, so it stays: deleting it would orphan the day's thread heading.
 */
export async function adminRemove(id: string): Promise<AdminQotdResult> {
  const row = await prisma.qotdPrompt.findUnique({ where: { id }, select: { dayKey: true } });
  if (!row) return { ok: false, status: 404, error: 'Not found' };
  if (row.dayKey && row.dayKey <= utcDayKey()) {
    return { ok: false, status: 409, error: 'That prompt has already run' };
  }
  await prisma.qotdPrompt.delete({ where: { id } });
  void invalidateCachedPrefix('qotd:');
  return { ok: true, id };
}
