/**
 * The invite page must never claim membership for someone who is not a member:
 * on a PUBLIC community any `/invite/<anything>` URL used to answer "You're
 * already in" to an anonymous visitor.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';

const h = vi.hoisted(() => ({
  getCommunity: vi.fn(),
  isInviteUsable: vi.fn(),
}));
vi.mock('@/lib/communities/detail.server', () => ({
  getCommunity: h.getCommunity,
}));
vi.mock('@/lib/communities/invites.server', () => ({
  isInviteUsable: h.isInviteUsable,
}));
vi.mock('@/lib/rate-limit.server', () => ({
  checkRateLimit: async () => ({
    allowed: true,
  }),
  getClientIp: () => '1.2.3.4',
}));

import { getInvitePreview } from '@/lib/communities/invite-preview.server';

const CODE = 'x'.repeat(32);
const req = new Request('http://x');

beforeEach(() => {
  h.getCommunity.mockReset();
  h.isInviteUsable.mockReset();
});

describe('getInvitePreview on a public community', () => {
  it('anonymous visitor and signed-in non-member: generic invalid, never "member"', async () => {
    h.getCommunity.mockResolvedValue({
      id: 'c',
      slug: 'pub',
      locked: false,
      joined: false,
    });
    expect(await getInvitePreview(req, 'pub', CODE, null)).toEqual({
      state: 'invalid',
    });
    expect(await getInvitePreview(req, 'pub', CODE, 'stranger')).toEqual({
      state: 'invalid',
    });
  });

  it('an actual member may still see "already in"', async () => {
    h.getCommunity.mockResolvedValue({
      id: 'c',
      slug: 'pub',
      locked: false,
      joined: true,
    });
    expect(await getInvitePreview(req, 'pub', CODE, 'me')).toEqual({
      state: 'member',
      slug: 'pub',
    });
  });
});

describe('getInvitePreview with input that is not a string', () => {
  // A server function's input is JSON the caller wrote: the TypeScript types are not a runtime check, and an object
  // code reaching the invite lookup is a database filter that matches any live invite.
  it.each([
    ['{ not: "" }', { not: '' }],
    ['{ startsWith: "a" }', { startsWith: 'a' }],
    ['an object carrying a length', { not: '', length: 20 }],
    ['an array', ['x'.repeat(32)]],
  ])('a code of %s is the generic invalid state, with no lookup', async (_label, code) => {
    h.getCommunity.mockResolvedValue({ id: 'c', slug: 'secret', locked: true, joined: false });
    h.isInviteUsable.mockResolvedValue(true);
    expect(await getInvitePreview(req, 'secret', code as unknown as string, null)).toEqual({ state: 'invalid' });
    expect(h.getCommunity).not.toHaveBeenCalled();
    expect(h.isInviteUsable).not.toHaveBeenCalled();
  });

  it('a slug that is not a string is the generic invalid state, with no lookup', async () => {
    expect(await getInvitePreview(req, { not: '' } as unknown as string, CODE, null)).toEqual({ state: 'invalid' });
    expect(h.getCommunity).not.toHaveBeenCalled();
  });

  it('a real code on a private community still previews', async () => {
    const community = { id: 'c', slug: 'secret', locked: true, joined: false };
    h.getCommunity.mockResolvedValue(community);
    h.isInviteUsable.mockResolvedValue(true);
    expect(await getInvitePreview(req, 'secret', CODE, null)).toEqual({ state: 'valid', community });
    expect(h.isInviteUsable).toHaveBeenCalledWith('c', CODE);
  });
});
