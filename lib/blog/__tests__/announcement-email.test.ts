/**
 * Mailing the live announcement: once per post, only while it is live, through an ordinary 'announcements' campaign
 * (so opt-outs, unsubscribe links, dedupe and the frequency cap all apply), and a failed send releases its claim.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const { prismaMock, currentMock, createCampaignMock } = vi.hoisted(() => ({
  prismaMock: {
    blogPost: {
      findFirst: vi.fn(),
      updateMany: vi.fn(),
      update: vi.fn(),
    },
  },
  currentMock: vi.fn(),
  createCampaignMock: vi.fn(),
}));

vi.mock('@/lib/prisma.server', () => ({ prisma: prismaMock }));
vi.mock('@/lib/sitewide-announcement.server', () => ({ getCurrentAnnouncement: currentMock }));
vi.mock('@/lib/email/campaign.server', () => ({ createCampaign: createCampaignMock }));

import { announcementEmailDraft, emailLiveAnnouncement } from '@/lib/blog/announcement-email.server';
import { SITE_URL } from '@/lib/seo';

const LIVE = {
  id: 'post1',
  slug: 'rmh-pmc-receives-tasking',
  title: 'RMH PMC receives tasking',
  description: 'The regiment has deployed.',
  image: null,
  business: 'rmh-pmc' as const,
  announcedAt: '2026-12-05T05:30:00.000Z',
  expiresAt: '2026-12-13T05:30:00.000Z',
  content: '# Body',
};

beforeEach(() => {
  vi.resetAllMocks();
  currentMock.mockResolvedValue(LIVE);
  prismaMock.blogPost.findFirst.mockResolvedValue({ announcementEmailedAt: null, updatedById: 'admin1' });
  prismaMock.blogPost.updateMany.mockResolvedValue({ count: 1 });
  createCampaignMock.mockResolvedValue({ id: 'camp1', total: 10, skipped: 0, duplicate: false });
});

describe('announcementEmailDraft', () => {
  it('uses the title as the subject and links the post', () => {
    const d = announcementEmailDraft(LIVE);
    expect(d.subject).toBe('RMH PMC receives tasking');
    expect(d.body).toContain('The regiment has deployed.');
    expect(d.body).toContain(`${SITE_URL}/blog/rmh-pmc-receives-tasking`);
  });
});

describe('emailLiveAnnouncement', () => {
  it('sends the live announcement once, as an announcements campaign to everyone, after claiming it', async () => {
    expect(await emailLiveAnnouncement()).toBe('camp1');
    expect(prismaMock.blogPost.updateMany).toHaveBeenCalledWith({
      where: { id: 'post1', announcementEmailedAt: null },
      data: { announcementEmailedAt: expect.any(Date) },
    });
    expect(createCampaignMock).toHaveBeenCalledWith(
      'admin1',
      expect.objectContaining({ category: 'announcements', audience: { mode: 'all' } }),
    );
    // A campaign override of the opt-outs or the frequency cap is never asked for.
    expect(createCampaignMock.mock.calls[0]![1]).not.toHaveProperty('ignoreFrequencyCap');
  });

  it('sends nothing without a live announcement, once it was mailed, or when another run claimed it', async () => {
    currentMock.mockResolvedValueOnce(null);
    expect(await emailLiveAnnouncement()).toBeNull();

    prismaMock.blogPost.findFirst.mockResolvedValueOnce({ announcementEmailedAt: new Date(), updatedById: 'admin1' });
    expect(await emailLiveAnnouncement()).toBeNull();

    prismaMock.blogPost.updateMany.mockResolvedValueOnce({ count: 0 });
    expect(await emailLiveAnnouncement()).toBeNull();

    expect(createCampaignMock).not.toHaveBeenCalled();
  });

  it('reads only a post not marked "don\'t email", and sends nothing when it is marked', async () => {
    prismaMock.blogPost.findFirst.mockResolvedValueOnce(null);
    expect(await emailLiveAnnouncement()).toBeNull();
    expect(prismaMock.blogPost.findFirst.mock.calls[0]![0].where).toMatchObject({
      id: 'post1',
      announcementNoEmail: false,
    });
    expect(prismaMock.blogPost.updateMany).not.toHaveBeenCalled();
    expect(createCampaignMock).not.toHaveBeenCalled();
  });

  it('sends nothing when no admin is recorded as the editor', async () => {
    prismaMock.blogPost.findFirst.mockResolvedValueOnce({ announcementEmailedAt: null, updatedById: null });
    expect(await emailLiveAnnouncement()).toBeNull();
    expect(prismaMock.blogPost.updateMany).not.toHaveBeenCalled();
    expect(createCampaignMock).not.toHaveBeenCalled();
  });

  it('releases the claim when the campaign cannot be created, so the next run retries', async () => {
    createCampaignMock.mockRejectedValueOnce(new Error('db down'));
    await expect(emailLiveAnnouncement()).rejects.toThrow('db down');
    expect(prismaMock.blogPost.update).toHaveBeenCalledWith({
      where: { id: 'post1' },
      data: { announcementEmailedAt: null },
    });
  });
});
