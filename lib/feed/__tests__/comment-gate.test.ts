/**
 * One check before a comment is stored, shared by the site's POST /api/rmharks/:id/comment and the developer API's
 * POST /api/v1/posts/{id}/comments (`prepareComment`): the thread is readable, the author's reply control lets the
 * commenter in, and a community post's comment passes the community gate (verification, AutoMod deny / remove /
 * hold / flag). An API key used to skip the reply control and AutoMod entirely; it may not any more.
 */
import { readFileSync } from 'node:fs';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOf } from '@/lib/__tests__/api-handlers-of';

type Gate =
  | { kind: 'allow'; flag?: { ruleName: string } }
  | { kind: 'deny'; status: 400 | 403 | 404; code: string; error: string; endsAt?: string | null }
  | { kind: 'hold'; ruleName: string }
  | { kind: 'remove'; ruleName: string };

const h = vi.hoisted(() => ({
  viewer: 'commenter' as string,
  post: null as null | {
    userId: string;
    replyControl: string;
    content: string;
    communityId: string | null;
    audience: string;
    deletedAt: Date | null;
  },
  canRead: true,
  follows: false,
  handle: 'commenter',
  gate: { kind: 'allow' } as Gate,
  gateCalls: 0,
  removed: [] as unknown[],
  modItems: [] as { action: string; entityId: string | null; payload?: unknown }[],
  created: [] as unknown[],
}));

vi.mock('@/lib/auth', () => ({
  auth: {
    api: {
      getSession: async () => ({ user: { id: h.viewer }, session: {} }),
    },
  },
}));
vi.mock('@/lib/rate-limit.server', () => ({ withRateLimitAsync: async () => null }));
vi.mock('@/lib/admin-audit.server', () => ({ getActiveBan: async () => null }));
vi.mock('@/lib/moderation/restrictions.server', () => ({
  restrictionResponse: async () => null,
  restrictionMessage: async () => null,
  isRestricted: async () => false,
}));
vi.mock('@/lib/communities/bans.server', () => ({ activeSanction: async () => null }));
vi.mock('@/lib/feed/audience.server', () => ({
  canReadThread: async () => h.canRead,
  canReadPostThread: async () => h.canRead,
}));
vi.mock('@/lib/communities/gate.server', () => ({
  gateCommunityContent: async () => {
    h.gateCalls += 1;
    return h.gate;
  },
  logRemoved: async (a: unknown) => {
    h.removed.push(a);
  },
}));
vi.mock('@/lib/communities/automod.server', () => ({
  recordModItem: async (a: { action: string; entityId: string | null; payload?: unknown }) => {
    h.modItems.push(a);
    return 'item1';
  },
}));
vi.mock('@/lib/safety/reconsider.server', () => ({ looksHostile: async () => false }));
vi.mock('@/lib/safety/pile-on.server', () => ({ noteReply: async () => {} }));
vi.mock('@/lib/safety/link-risk.server', () => ({ recordLinkDomains: async () => {} }));
vi.mock('@/lib/social/engagement.server', () => ({
  createComment: async (a: { parentId: string | null }) => {
    // The service refuses a parent that is not a comment on this post (lib/feed/__tests__/comment-write-visibility).
    if (a.parentId === 'foreign') return { ok: false, found: true, invalidParent: true };
    h.created.push(a);
    return {
      ok: true,
      found: true,
      comment: {
        id: 'c1',
        content: 'hello',
        createdAt: new Date(),
        parentId: null,
        rmheetId: 'p1',
        userId: h.viewer,
        user: { id: h.viewer },
      },
    };
  },
}));
vi.mock('@/lib/api/serializers.server', () => ({
  apiAuthorSelect: {},
  serializeAuthor: () => ({}),
  parsePage: () => ({ limit: 1, cursor: null }),
  page: () => ({}),
}));
vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    rMHark: { findUnique: async () => h.post },
    rMHarkComment: { update: async () => ({}) },
    follow: { findUnique: async () => (h.follows ? { followerId: 'author' } : null) },
    user: { findUnique: async () => ({ id: h.viewer, handle: h.handle, name: null, image: null }) },
  },
}));
vi.mock('@/lib/api/with-developer-api.server', () => ({
  apiOptions: () => new Response(null),
  withDeveloperApi: async (
    _req: Request,
    fn: (c: {
      userId: string;
      requestId: string;
      json: (b: unknown, s?: number) => Response;
      error: (c: string, m: string, s: number) => Response;
    }) => Promise<Response>,
  ) =>
    fn({
      userId: h.viewer,
      requestId: 'req_test',
      json: (b, s = 200) => Response.json(b, { status: s }),
      error: (code, message, s) => Response.json({ error: { code, message } }, { status: s }),
    }),
}));

import { prepareComment } from '@/lib/feed/comment-gate.server';
import { route as SiteComment } from '@/lib/feed/api/rmharks.$id.comment.server';
import { Route as V1Comments } from '../../../app/routes/api/v1/posts/$id/comments';

type Handler = (a: { request: Request; params: Record<string, string> }) => Promise<Response>;
const send = (route: unknown, body: Record<string, unknown> = { content: 'hello' }) =>
  handlersOf<Handler>(route).POST!({
    request: new Request('https://x.test/x', {
      method: 'POST',
      headers: {
        'content-type': 'application/json',
        'cf-connecting-ip': '1.1.1.1',
        cookie: 'better-auth.session_token=t',
      },
      body: JSON.stringify(body),
    }),
    params: { id: 'p1' },
  });
const v1 = (body?: Record<string, unknown>) => send(V1Comments, body);
const site = (body?: Record<string, unknown>) => send(SiteComment, body);
type V1Error = { error: { code: string; message: string; type?: string; endsAt?: string | null } };

beforeEach(() => {
  h.viewer = 'commenter';
  h.post = {
    userId: 'author',
    replyControl: 'EVERYONE',
    content: 'hello @friend',
    communityId: null,
    audience: 'PUBLIC',
    deletedAt: null,
  };
  h.canRead = true;
  h.follows = false;
  h.handle = 'commenter';
  h.gate = { kind: 'allow' };
  h.gateCalls = 0;
  h.removed = [];
  h.modItems = [];
  h.created = [];
});

describe('prepareComment', () => {
  const prep = () => prepareComment({ postId: 'p1', userId: h.viewer, content: 'hello', parentId: null });

  it('is not found for a thread the commenter cannot read, before any other answer', async () => {
    h.canRead = false;
    h.post!.replyControl = 'MENTIONED';
    expect(await prep()).toEqual({ kind: 'not_found' });
    h.post = null;
    expect(await prep()).toEqual({ kind: 'not_found' });
  });

  it('holds the author’s reply control: FOLLOWING lets in only who the author follows', async () => {
    h.post!.replyControl = 'FOLLOWING';
    expect(await prep()).toEqual({ kind: 'reply_limited' });
    h.follows = true;
    expect((await prep()).kind).toBe('allow');
  });

  it('holds MENTIONED, and always lets the author reply', async () => {
    h.post!.replyControl = 'MENTIONED';
    expect(await prep()).toEqual({ kind: 'reply_limited' });
    h.handle = 'friend';
    expect((await prep()).kind).toBe('allow');
    h.handle = 'nobody';
    h.viewer = 'author';
    expect((await prep()).kind).toBe('allow');
  });

  it('runs the community gate only on a community’s post', async () => {
    expect(await prep()).toEqual({
      kind: 'allow',
      target: { userId: 'author', replyControl: 'EVERYONE', communityId: null },
      flagRule: null,
    });
    expect(h.gateCalls).toBe(0);
    h.post!.communityId = 'comm1';
    h.gate = { kind: 'allow', flag: { ruleName: 'Watch' } };
    expect(await prep()).toMatchObject({ kind: 'allow', flagRule: 'Watch' });
    expect(h.gateCalls).toBe(1);
  });

  it('logs an AutoMod removal and files a hold with the reply’s parent', async () => {
    h.post!.communityId = 'comm1';
    h.gate = { kind: 'remove', ruleName: 'Links' };
    expect(await prep()).toEqual({ kind: 'removed', ruleName: 'Links' });
    expect(h.removed).toHaveLength(1);
    h.gate = { kind: 'hold', ruleName: 'New accounts' };
    expect(await prepareComment({ postId: 'p1', userId: h.viewer, content: ' hi ', parentId: 'c0' })).toEqual({
      kind: 'held',
      itemId: 'item1',
    });
    expect(h.modItems.at(-1)).toMatchObject({
      action: 'hold',
      entityId: null,
      payload: { content: 'hi', parentId: 'c0' },
    });
  });
});

describe('POST /api/v1/posts/{id}/comments goes through the same check', () => {
  it('refuses a reply the author’s reply control leaves out, and creates nothing', async () => {
    h.post!.replyControl = 'FOLLOWING';
    const res = await v1();
    expect(res.status).toBe(403);
    expect(((await res.json()) as V1Error).error.code).toBe('forbidden');
    expect(h.created).toHaveLength(0);
  });

  it('is not found on a thread the key owner cannot read', async () => {
    h.canRead = false;
    expect((await v1()).status).toBe(404);
    expect(h.created).toHaveLength(0);
  });

  it('queues an AutoMod hold for the moderators instead of publishing it', async () => {
    h.post!.communityId = 'comm1';
    h.gate = { kind: 'hold', ruleName: 'New accounts' };
    const res = await v1({ content: 'hello', parent_id: 'c0' });
    expect(res.status).toBe(202);
    expect(await res.json()).toEqual({ status: 'held', id: 'item1' });
    expect(h.created).toHaveLength(0);
    expect(h.modItems).toHaveLength(1);
  });

  it('refuses an AutoMod removal as 422 automod_removed', async () => {
    h.post!.communityId = 'comm1';
    h.gate = { kind: 'remove', ruleName: 'Links' };
    const res = await v1();
    expect(res.status).toBe(422);
    expect(((await res.json()) as V1Error).error.code).toBe('automod_removed');
    expect(h.created).toHaveLength(0);
    expect(h.removed).toHaveLength(1);
  });

  it('passes the gate’s own refusal through (verification)', async () => {
    h.post!.communityId = 'comm1';
    h.gate = { kind: 'deny', status: 403, code: 'verification_email', error: 'Verify your email first.' };
    const res = await v1();
    expect(res.status).toBe(403);
    const body = (await res.json()) as V1Error;
    expect(body.error).toMatchObject({ code: 'verification_email', type: 'authorization_error' });
    expect(h.created).toHaveLength(0);
  });

  it('refuses a parent comment from another post', async () => {
    const res = await v1({ content: 'hello', parent_id: 'foreign' });
    expect(res.status).toBe(400);
    expect(((await res.json()) as V1Error).error.message).toBe('parent_id is not a comment on this post.');
    expect(h.created).toHaveLength(0);
  });

  it('creates an allowed comment and files an AutoMod flag for it', async () => {
    h.post!.communityId = 'comm1';
    h.gate = { kind: 'allow', flag: { ruleName: 'Watch' } };
    expect((await v1()).status).toBe(201);
    expect(h.created).toHaveLength(1);
    expect(h.modItems).toEqual([expect.objectContaining({ action: 'flag', entityId: 'c1', ruleName: 'Watch' })]);
  });
});

describe('POST /api/rmharks/:id/comment keeps its answers', () => {
  it('refuses a limited reply with POST_REPLY_LIMITED', async () => {
    h.post!.replyControl = 'MENTIONED';
    const res = await site();
    expect(res.status).toBe(403);
    expect(((await res.json()) as { code: string }).code).toBe('POST_REPLY_LIMITED');
    expect(h.created).toHaveLength(0);
  });

  it('answers a hold as a pending comment and a removal as 422', async () => {
    h.post!.communityId = 'comm1';
    h.gate = { kind: 'hold', ruleName: 'New accounts' };
    const held = await site();
    expect(held.status).toBe(201);
    expect(await held.json()).toMatchObject({ id: 'held_item1', held: true, pending: true });
    h.gate = { kind: 'remove', ruleName: 'Links' };
    const removed = await site();
    expect(removed.status).toBe(422);
    expect(((await removed.json()) as { code: string }).code).toBe('automod_removed');
    expect(h.created).toHaveLength(0);
  });

  it('passes a gate refusal through with its code', async () => {
    h.post!.communityId = 'comm1';
    h.gate = { kind: 'deny', status: 403, code: 'verification_age', error: 'Too new.' };
    const res = await site();
    expect(res.status).toBe(403);
    expect(await res.json()).toEqual({ error: 'Too new.', code: 'verification_age' });
  });

  it('creates an allowed comment', async () => {
    expect((await site()).status).toBe(201);
    expect(h.created).toHaveLength(1);
  });
});

describe('the site and the developer API share it', () => {
  it.each(['lib/feed/api/rmharks.$id.comment.server.ts', 'app/routes/api/v1/posts/$id/comments.ts'])(
    '%s calls prepareComment, not the reply control or the community gate itself',
    (p) => {
      const s = readFileSync(p, 'utf8');
      expect(s).toMatch(/import \{ prepareComment \} from '@\/lib\/feed\/comment-gate\.server'/);
      expect(s).toMatch(/prepareComment\(/);
      expect(s).not.toMatch(/gateCommunityContent\(/);
      expect(s).not.toMatch(/canReplyToPost\(/);
    },
  );
});
