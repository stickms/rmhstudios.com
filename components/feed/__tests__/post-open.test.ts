/**
 * Every way a post surface opens a post goes through `usePostNavigate` (components/feed/post-open.tsx): the post's page
 * by default, and the panel when a post is open over the 3D world (docs/world.md, "Owner amendment, 2026-12-06: posts
 * open over the world"), so a related post, a quoted original or a comment button inside the panel never leaves the
 * world. The repo has no DOM library: the helper is tested directly, and each trigger by its handler's source.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { openPostHref } from '../post-open';

const read = (p: string) => readFileSync(join(__dirname, '../../..', p), 'utf8');

describe('openPostHref', () => {
  it('opens the post in the panel when there is one, and never asks the router', () => {
    const open = vi.fn();
    const navigate = vi.fn();
    openPostHref('/u/ada/post/p1', open, navigate, { resetScroll: false });
    expect(open).toHaveBeenCalledWith('/u/ada/post/p1');
    expect(navigate).not.toHaveBeenCalled();
  });

  it('goes to the post’s page otherwise, with the card’s scroll option', () => {
    const navigate = vi.fn();
    openPostHref('/u/ada/post/p1', null, navigate, { resetScroll: false });
    expect(navigate).toHaveBeenCalledWith({ to: '/u/ada/post/p1', resetScroll: false });
    openPostHref('/u/ada/post/p2', null, navigate);
    expect(navigate).toHaveBeenLastCalledWith({ to: '/u/ada/post/p2' });
  });
});

describe('each trigger opens its post through usePostNavigate', () => {
  const card = read('components/feed/RMHarkCard.tsx');
  const actions = read('components/feed/RMHarkActions.tsx');
  /** The source of the handler that begins at `start`, up to its first `};` or `),` at the same indent. */
  const handler = (src: string, start: string) => {
    const at = src.indexOf(start);
    expect(at, start).toBeGreaterThan(-1);
    return src.slice(at, at + 900);
  };

  it('no post surface asks the router for a post itself', () => {
    expect(card).not.toMatch(/\bnavigate\(/);
    expect(actions).not.toMatch(/\bnavigate\(/);
    expect(card).toContain('const openPost = usePostNavigate();');
    expect(actions).toContain('const openPost = usePostNavigate();');
  });

  it('a card’s click', () => {
    expect(handler(card, 'const handleCardClick')).toContain('openPost(postHref(item.user, actualId)');
  });

  it('`o` on the focused post', () => {
    expect(handler(card, "  usePostAction(\n    item.id,\n    'open',")).toContain('() => openPost(postHref(item.user, actualId)');
  });

  it('Enter on the card', () => {
    expect(handler(card, 'const handleCardKeyDown')).toContain('openPost(postHref(item.user, actualId)');
  });

  it('the quoted original, by click and by Enter', () => {
    const quoted = handler(card, '{item.original && (');
    expect(quoted.match(/openPost\(postHref\(freshOriginalUser, item\.original\.id\)/g)).toHaveLength(2);
  });

  it('a comment button with no reply field of its own', () => {
    expect(handler(actions, 'const handleCommentClick')).toMatch(/openPost\(`\/u\/\$\{item\.user\?\.handle \|\| item\.user\?\.id\}\/post\/\$\{actualId\}`\)/);
  });

  it('the panel answers them: WorldPost provides its link handler to the post inside it', () => {
    const panel = read('components/world/WorldPost.tsx');
    expect(panel).toMatch(/<PostOpenContext\.Provider value=\{onLink\}>[\s\S]*<PostDetail/);
  });
});
