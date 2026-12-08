/**
 * Send the live sitewide announcement to the `announcements` mailing list. Server-only.
 *
 * Runs every minute from the Log publication job (`./publication-jobs.server.ts`), so an announcement is mailed
 * within a minute of going live, whether it was published at once or on a schedule. Each announcement post is mailed
 * at most once: `BlogPost.announcementEmailedAt` is claimed with a conditional update before anything is sent, so
 * two workers, a retry or a later re-announcement never mail it again.
 *
 * The send is an ordinary admin campaign (`createCampaign`, category 'announcements', audience everyone), so every
 * mailing rule applies unchanged: people who opted out of announcements are left out, every email carries a one-click
 * unsubscribe for the list, nobody gets the same message twice, and the bulk frequency cap holds. The campaign is
 * recorded as written by the admin who last saved the post, and appears with the others on /admin/email.
 */
import { prisma } from '@/lib/prisma.server';
import { getCurrentAnnouncement, type CurrentAnnouncement } from '@/lib/sitewide-announcement.server';
import { createCampaign } from '@/lib/email/campaign.server';
import { getBusiness } from '@/lib/businesses';
import { SITE_URL } from '@/lib/seo';
import { MAX_SUBJECT } from '@/lib/email/campaign-limits';
import { publishedLogWhere } from '@/lib/blog/publication';

/** Pure: the email for an announcement. Plain text: the campaign renderer escapes it and links the bare URL. */
export function announcementEmailDraft(a: Pick<CurrentAnnouncement, 'title' | 'description' | 'slug' | 'business'>): {
  subject: string;
  body: string;
} {
  const business = getBusiness(a.business).name;
  const url = `${SITE_URL}/blog/${a.slug}`;
  const body = [`${business} announcement`, a.description.trim(), `Read the full announcement: ${url}`]
    .filter((p) => p !== '')
    .join('\n\n');
  return { subject: a.title.trim().slice(0, MAX_SUBJECT), body };
}

/**
 * Mail the live announcement if it has not been mailed. Returns the campaign id, or null when there is nothing to send
 * (no live announcement, already mailed, marked "don't email", or nobody recorded as its editor).
 */
export async function emailLiveAnnouncement(): Promise<string | null> {
  const a = await getCurrentAnnouncement();
  if (!a) return null;
  // Still published now (the cached announcement can trail an unpublish by its TTL), and not marked "don't email".
  const post = await prisma.blogPost.findFirst({
    where: { id: a.id, announcementNoEmail: false, ...publishedLogWhere(new Date()) },
    select: { announcementEmailedAt: true, updatedById: true },
  });
  if (!post || post.announcementEmailedAt !== null || !post.updatedById) return null;

  // Claim before sending: only the run whose update matched sends.
  const claimed = await prisma.blogPost.updateMany({
    where: { id: a.id, announcementEmailedAt: null },
    data: { announcementEmailedAt: new Date() },
  });
  if (claimed.count === 0) return null;

  const { subject, body } = announcementEmailDraft(a);
  try {
    const campaign = await createCampaign(post.updatedById, {
      subject,
      body,
      category: 'announcements',
      audience: { mode: 'all' },
    });
    return campaign.id;
  } catch (error) {
    // Nothing was queued: release the claim so the next run tries again.
    await prisma.blogPost.update({ where: { id: a.id }, data: { announcementEmailedAt: null } });
    throw error;
  }
}
