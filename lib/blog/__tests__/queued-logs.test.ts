/**
 * Logs queued in code: every entry would pass the editor's own validation, and the publish job creates each one
 * once, as a scheduled Log, only inside its window. Prisma is stood in for; no database.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { Prisma } from '@prisma/client';
import { blogPostSchema } from '@/lib/admin/schemas';
import { QUEUED_LOGS, type QueuedLog } from '@/lib/blog/queued-logs';

const m = vi.hoisted(() => ({
  findMany: vi.fn(),
  create: vi.fn(),
  saveRevision: vi.fn(),
}));

vi.mock('@/lib/prisma.server', () => {
  const tx = { blogPost: { create: m.create } };
  return {
    prisma: {
      blogPost: { findMany: m.findMany },
      $transaction: (fn: (t: typeof tx) => Promise<unknown>) => fn(tx),
    },
  };
});
vi.mock('@/lib/blog/publication.server', () => ({ saveRevision: m.saveRevision }));

const { createQueuedLogs } = await import('@/lib/blog/queued-logs.server');

const NOW = new Date('2026-12-07T12:00:00Z');
const entry = (over: Partial<QueuedLog> = {}): QueuedLog => ({
  slug: 'a-log',
  title: 'A Log',
  description: 'About it.',
  business: 'rmh-pmc',
  announcement: true,
  announcementExpiresAt: '2026-12-14T00:00:00-08:00',
  until: '2026-12-14T00:00:00-08:00',
  content: '# A Log\n\nBody.\n',
  ...over,
});

describe('QUEUED_LOGS', () => {
  it('passes the editor’s validation, with unique slugs and windows that end', () => {
    const slugs = new Set<string>();
    for (const log of QUEUED_LOGS) {
      const parsed = blogPostSchema.safeParse({ ...log, date: '', status: 'scheduled', publishAt: log.publishAt ?? null });
      expect(parsed.success, `${log.slug}: ${parsed.error?.message ?? ''}`).toBe(true);
      expect(slugs.has(log.slug), `duplicate slug ${log.slug}`).toBe(false);
      slugs.add(log.slug);
      expect(Number.isNaN(Date.parse(log.until))).toBe(false);
      if (log.publishAt) expect(Date.parse(log.publishAt)).toBeLessThan(Date.parse(log.until));
    }
  });
});

describe('createQueuedLogs', () => {
  beforeEach(() => {
    m.findMany.mockReset().mockResolvedValue([]);
    m.create.mockReset().mockResolvedValue({ id: 'p1' });
    m.saveRevision.mockReset().mockResolvedValue(undefined);
  });

  it('creates a missing entry as a Log scheduled for now, with its first revision', async () => {
    expect(await createQueuedLogs(NOW, [entry()])).toEqual(['a-log']);
    const data = m.create.mock.calls[0]![0].data;
    expect(data).toMatchObject({
      slug: 'a-log',
      status: 'scheduled',
      publishAt: NOW,
      date: '',
      announcement: true,
      business: 'rmh-pmc',
      announcedAt: null,
      announcementExpiresAt: new Date('2026-12-14T08:00:00Z'),
    });
    expect(m.saveRevision).toHaveBeenCalledWith(expect.anything(), expect.objectContaining({ postId: 'p1', authorId: null }));
  });

  it('mails the list unless the entry says not to', async () => {
    await createQueuedLogs(NOW, [entry(), entry({ slug: 'quiet', announcementNoEmail: true })]);
    expect(m.create.mock.calls[0]![0].data.announcementNoEmail).toBe(false);
    expect(m.create.mock.calls[1]![0].data.announcementNoEmail).toBe(true);
  });

  it('honours a later publishAt', async () => {
    await createQueuedLogs(NOW, [entry({ publishAt: '2026-12-08T09:00:00-08:00' })]);
    expect(m.create.mock.calls[0]![0].data.publishAt).toEqual(new Date('2026-12-08T17:00:00Z'));
  });

  it('never touches a slug that exists', async () => {
    m.findMany.mockResolvedValue([{ slug: 'a-log' }]);
    expect(await createQueuedLogs(NOW, [entry()])).toEqual([]);
    expect(m.create).not.toHaveBeenCalled();
  });

  it('ignores an entry whose window has ended, without reading the database', async () => {
    expect(await createQueuedLogs(NOW, [entry({ until: '2026-12-07T11:59:59Z' })])).toEqual([]);
    expect(m.findMany).not.toHaveBeenCalled();
  });

  it('treats losing the create race to another worker as done', async () => {
    m.create.mockRejectedValue(new Prisma.PrismaClientKnownRequestError('unique', { code: 'P2002', clientVersion: 'x' }));
    expect(await createQueuedLogs(NOW, [entry()])).toEqual([]);
  });

  it('rethrows any other failure', async () => {
    m.create.mockRejectedValue(new Error('down'));
    await expect(createQueuedLogs(NOW, [entry()])).rejects.toThrow('down');
  });
});
