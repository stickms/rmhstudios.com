/**
 * The bot reply tick feeds a comment's ancestor chain to the model and posts the result publicly,
 * so a deleted or moderator-removed reply must reach the prompt only as the placeholder the thread
 * shows, and a deleted target or a deleted post gets no reply at all.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

type CommentNode = {
  content: string;
  parentId: string | null;
  rmheetId: string;
  deletedAt: Date | null;
  deletedByAdmin: boolean;
};
type PostRow = {
  content: string;
  deletedAt: Date | null;
  original: { content: string; deletedAt: Date | null } | null;
};

const h = vi.hoisted(() => ({
  comments: {} as Record<string, CommentNode>,
  posts: {} as Record<string, PostRow>,
}));

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    rMHarkComment: {
      findUnique: async ({ where }: { where: { id: string } }) => h.comments[where.id] ?? null,
    },
    rMHark: {
      findFirst: async ({ where }: { where: { id: string; deletedAt?: null } }) => {
        const p = h.posts[where.id];
        if (!p) return null;
        if (where.deletedAt === null && p.deletedAt) return null;
        return p;
      },
    },
  },
}));
vi.mock('@/lib/rmhark-ai/generate.server', () => ({
  isRmharkAIConfigured: vi.fn(() => true),
  generateBotProfile: vi.fn(),
  generatePost: vi.fn(),
  generateReactionPost: vi.fn(),
  generateReply: vi.fn(),
  generateDirectMessageReply: vi.fn(),
  generateDirectMessageOpener: vi.fn(),
}));
vi.mock('@/lib/rmhark-ai/image.server', () => ({
  isImageGenConfigured: vi.fn(() => false),
  generatePostImage: vi.fn(),
}));

import { prismaBotRepo } from '@/lib/rmhark-ai/bot-worker.server';

const node = (over: Partial<CommentNode>): CommentNode => ({
  content: '',
  parentId: null,
  rmheetId: 'p1',
  deletedAt: null,
  deletedByAdmin: false,
  ...over,
});

beforeEach(() => {
  h.comments = {};
  h.posts = { p1: { content: 'the post', deletedAt: null, original: null } };
});

describe('bot reply context never carries a deleted reply', () => {
  it('replaces deleted and moderator-removed ancestors with the thread placeholder', async () => {
    h.comments.root = node({ content: 'phone 555-0100', deletedAt: new Date(), deletedByAdmin: true });
    h.comments.mid = node({ content: 'regretted words', parentId: 'root', deletedAt: new Date() });
    h.comments.leaf = node({ content: 'live reply', parentId: 'mid' });

    const rc = await prismaBotRepo.buildReplyContext('leaf', 4);
    expect(rc?.thread).toEqual([
      '[This reply was removed by site moderation]',
      '[This reply was deleted by the user]',
      'live reply',
    ]);
    expect(JSON.stringify(rc)).not.toMatch(/555-0100|regretted/);
  });

  it('gives no context for a deleted target', async () => {
    h.comments.gone = node({ content: 'removed', deletedAt: new Date(), deletedByAdmin: true });
    expect(await prismaBotRepo.buildReplyContext('gone', 4)).toBeNull();
  });

  it('gives no context on a deleted post, and drops a deleted quoted original', async () => {
    h.comments.c = node({ content: 'hi' });
    h.posts.p1 = { content: 'the post', deletedAt: new Date(), original: null };
    expect(await prismaBotRepo.buildReplyContext('c', 4)).toBeNull();

    h.posts.p1 = {
      content: 'the post',
      deletedAt: null,
      original: { content: 'deleted quote', deletedAt: new Date() },
    };
    const rc = await prismaBotRepo.buildReplyContext('c', 4);
    expect(rc?.quotedPostContent).toBe('');
    expect(rc?.postContent).toBe('the post');
  });
});
