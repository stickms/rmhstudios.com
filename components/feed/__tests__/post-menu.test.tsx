/**
 * The three dots (owner, 2026-11-13): every post on the home feed has a menu behind them, every "More" that opens a
 * menu is the same trigger, and the feed row does not pay for the menu until one is opened.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { PostMenuTrigger } from '../PostMenuTrigger';
import { readCss } from '../../../lib/__tests__/css-source';

// feed.css is an entry sheet of partials (css-split-contract): read it as the build sees it.
const read = (name: string) => readCss(join(__dirname, '..', name));

describe('the post menu trigger', () => {
  it('is an icon-only button that names itself and says it opens a menu', () => {
    const out = renderToString(createElement(PostMenuTrigger, { label: 'Post actions', open: false }));
    // One shared control (`FeedAction`), so the markup is its; the contract is these attributes, in any order.
    expect(out).toMatch(/^<button type="button"/);
    for (const attr of ['aria-label="Post actions"', 'title="Post actions"', 'aria-haspopup="menu"', 'aria-expanded="false"']) {
      expect(out).toContain(attr);
    }
    // The glyph is decoration; the name is the label.
    expect(out).toMatch(/<svg[^>]*aria-hidden="true"/);
    expect(out).not.toMatch(/>More</);
    expect(renderToString(createElement(PostMenuTrigger, { label: 'Post actions', open: true }))).toContain(
      'aria-expanded="true"',
    );
  });

  it('keeps a 44px hit area without making its line taller', () => {
    const css = read('feed.css');
    expect(css).toMatch(/\.feed-actions \.feed-action::after,\s*\.feed-action--icon::after \{\s*inset: -14px;/);
    expect(css).toMatch(/\.feed-action__icon \{[^}]*inline-size: 16px;\s*block-size: 16px;/);
  });
});

describe('where the dots are', () => {
  it('on the home feed row, the post card, the post page and a reply: one trigger', () => {
    for (const file of ['FeedRow.tsx', 'RMHarkOverflowMenu.tsx', 'CommentItem.tsx']) {
      expect(read(file), file).toContain('<PostMenuTrigger');
    }
    // No menu is opened by the word any more.
    for (const file of ['RMHarkOverflowMenu.tsx', 'CommentItem.tsx', 'FeedRow.tsx']) {
      expect(read(file), file).not.toContain("t('action-more'");
    }
  });

  it('the feed row fetches the menu on first use, never with the feed', () => {
    const row = read('FeedRow.tsx');
    expect(row).toMatch(/const loadFeedRowMenu = \(\) => \{[^}]*return import\('@\/components\/feed\/FeedRowMenu'\);/);
    // With the chunk come the namespaces its mute rows read, so the labels never flash their English fallback.
    expect(row).toMatch(/loadNamespaces\(FEED_ROW_MENU_NAMESPACES\)/);
    expect(row).not.toMatch(/from '[^']*RMHarkOverflowMenu'/);
    expect(row).not.toMatch(/from '[^']*FeedRowMenu'/);
  });

  it('opens on the press once the chunk is in: preloaded on idle and on approach, never a plain lazy()', () => {
    const row = read('FeedRow.tsx');
    // A plain lazy() suspends on its first render even with the chunk loaded, and React holds the reveal for 300 ms.
    expect(row).toContain('const FeedRowMenu = preloadable(loadFeedRowMenu);');
    expect(row).not.toMatch(/lazy\(loadFeedRowMenu\)/);
    expect(row).toMatch(/whenIdle\(\(\) => void FeedRowMenu\.preload\(\)\)/);
    for (const on of ['onPointerEnter', 'onPointerDown', 'onFocus']) {
      expect(row, on).toContain(`${on}={() => void FeedRowMenu.preload()}`);
    }
  });

  it('ends each group with the row that cannot be undone, in the danger tone', () => {
    const menu = read('RMHarkOverflowMenu.tsx');
    const at = (needle: string) => {
      const i = menu.indexOf(needle);
      expect(i, needle).toBeGreaterThan(-1);
      return i;
    };
    // The pin rows live in PinMenuItems (s05-19 profile-pins: up to three, with Move up / Move down); the group
    // still ends with Delete.
    expect(at('<PinMenuItems')).toBeLessThan(at('icon={Trash2} tone="danger"'));
    expect(read('PinMenuItems.tsx')).toMatch(/icon=\{\s*Pin\s*\}/);
    expect(at('icon={Flag}')).toBeLessThan(at('icon={VolumeX}'));
    expect(at('icon={VolumeX}')).toBeLessThan(at('icon={Ban} tone="danger"'));
  });
});

describe('the action row leads with icons and keeps its names (K8 as amended)', () => {
  it('Like, Repost and Reply are an icon, a hidden word and a count', () => {
    // Each is a `FeedAction` given its icon, its name and its count; the control draws the icon, the hidden word and the
    // count the same way everywhere (components/ui/feed-action.tsx).
    const src = read('RMHarkActions.tsx');
    for (const [icon, label, count] of [
      ['Heart', 'likeLabel', 'likeCount'],
      ['Repeat2', 'repostLabel', 'repostCount'],
      ['MessageCircle', 'replyLabel', 'commentCount'],
    ]) {
      expect(src).toMatch(
        new RegExp(`<FeedAction[^>]*icon=\\{${icon}\\}[^>]*label=\\{${label}\\}[^>]*count=\\{formatCount\\(${count}\\)\\}`),
      );
    }
    const action = readFileSync(join(__dirname, '..', '..', 'ui', 'feed-action.tsx'), 'utf8');
    expect(action).toMatch(/<Icon\s+className="feed-action__icon"[^>]*aria-hidden\s*\/>/);
    expect(action).toMatch(/<span className="sr-only">\{label\}<\/span>/);
  });
});
