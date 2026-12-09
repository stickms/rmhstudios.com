/**
 * The invite page's data (server-only): the locked preview of the community plus
 * whether `code` can be used. An invalid code answers with the same generic
 * result whatever is wrong with it, and the lookup is rate-limited per IP so the
 * page cannot be used to probe codes.
 */
import { getCommunity, type CommunityDetail } from '@/lib/communities/detail.server';
import { isInviteUsable } from '@/lib/communities/invites.server';
import { checkRateLimit, getClientIp } from '@/lib/rate-limit.server';

export type InvitePreview =
  | { state: 'invalid' }
  /** A signed-in member: nothing to accept. */
  | { state: 'member'; slug: string }
  | { state: 'valid'; community: CommunityDetail };

export async function getInvitePreview(
  request: Request,
  slug: string,
  code: string,
  viewerId: string | null,
): Promise<InvitePreview> {
  const { allowed } = await checkRateLimit(getClientIp(request), {
    limit: 30,
    windowMs: 60_000,
    prefix: 'community-invite-page',
  });
  // The types are not a runtime check: a server function's input is JSON the caller wrote, and an object `code`
  // (`{ not: '' }`) would match any live invite of the community in the lookup below.
  if (!allowed || typeof slug !== 'string' || typeof code !== 'string' || code.length < 16 || code.length > 64) {
    return { state: 'invalid' };
  }

  const community = await getCommunity(slug, viewerId);
  if (!community) return { state: 'invalid' };
  if (!community.locked) {
    // Never tell a non-member of a public community "you're already in": only
    // someone who actually belongs sees that. Everyone else gets the generic
    // invalid state (the invite page is for private communities).
    return community.joined ? { state: 'member', slug: community.slug } : { state: 'invalid' };
  }
  if (!(await isInviteUsable(community.id, code))) return { state: 'invalid' };
  return { state: 'valid', community };
}
