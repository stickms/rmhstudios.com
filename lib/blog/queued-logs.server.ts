/**
 * Creates the Logs listed in `./queued-logs.ts` that do not exist yet, as scheduled Logs. Run by the every-minute
 * publish job just before `publishDueLogs`, which then publishes them through the same path as the editor's
 * Schedule button. Create-only: an existing slug is never touched, and a create that loses a race to another
 * worker is a no-op.
 */
import { Prisma } from '@prisma/client';
import { prisma } from '@/lib/prisma.server';
import { saveRevision } from '@/lib/blog/publication.server';
import { QUEUED_LOGS, type QueuedLog } from '@/lib/blog/queued-logs';

/** The entries still in their window at `now`. */
export function activeQueuedLogs(logs: readonly QueuedLog[], now: Date): QueuedLog[] {
  return logs.filter((log) => new Date(log.until) > now);
}

/** Returns the slugs it created. */
export async function createQueuedLogs(now: Date = new Date(), logs: readonly QueuedLog[] = QUEUED_LOGS): Promise<string[]> {
  const active = activeQueuedLogs(logs, now);
  if (active.length === 0) return [];

  // bounded: one row per queued entry still in its window, a handful
  const existing = await prisma.blogPost.findMany({
    where: { slug: { in: active.map((log) => log.slug) } },
    select: { slug: true },
  });
  const have = new Set(existing.map((row) => row.slug));

  const created: string[] = [];
  for (const log of active) {
    if (have.has(log.slug)) continue;
    const { slug, title, description, content } = log;
    try {
      await prisma.$transaction(async (tx) => {
        const row = await tx.blogPost.create({
          data: {
            slug,
            title,
            description,
            content,
            tags: [],
            // An empty date becomes the publish day when the Log goes live (FR-7).
            date: '',
            status: 'scheduled',
            publishAt: log.publishAt ? new Date(log.publishAt) : now,
            publishedAt: null,
            announcement: log.announcement,
            announcementNoEmail: log.announcementNoEmail === true,
            business: log.business,
            // Stamped by `publishDueLogs` when the Log goes live, as for a scheduled Log.
            announcedAt: null,
            announcementExpiresAt: log.announcementExpiresAt ? new Date(log.announcementExpiresAt) : null,
          },
          select: { id: true },
        });
        await saveRevision(tx, { postId: row.id, authorId: null, title, description, tags: [], content });
      });
      created.push(slug);
    } catch (error) {
      // Another worker created it first.
      if (error instanceof Prisma.PrismaClientKnownRequestError && error.code === 'P2002') continue;
      throw error;
    }
  }
  return created;
}
