import type { RouterManagedTag } from '@tanstack/react-router';
import { describe, expect, it } from 'vitest';
import { ROOT_META } from '@/lib/root-head';
import { SITE_URL, buildMeta, noindexHead } from '@/lib/seo';
import { withPagePreview } from './page-preview';

type MetaTag = Record<string, unknown>;

/** The tags TanStack renders for a page: the page's own over the root's, by name. */
function tagsOf(own: MetaTag[]): RouterManagedTag[] {
  const byKey = new Map<unknown, MetaTag>();
  for (const m of [...ROOT_META, ...own] as MetaTag[]) {
    byKey.set('title' in m ? 'title' : 'charSet' in m ? 'charSet' : (m.property ?? m.name), m);
  }
  return [...byKey.values()].map((m) =>
    'title' in m ? { tag: 'title', children: m.title as string } : ({ tag: 'meta', attrs: m } as RouterManagedTag),
  );
}

const read = (tags: RouterManagedTag[], key: string) =>
  tags.filter((t) => t.tag === 'meta' && (t.attrs?.property ?? t.attrs?.name) === key).map((t) => t.attrs?.content);

describe('the preview of a page whose head() gives none', () => {
  it('is its own title, description, address and card, each tag once', () => {
    const tags = withPagePreview(tagsOf(noindexHead('Drafts', 'Posts you have not published.').meta), '/drafts');
    const card = expect.stringMatching(new RegExp(`^${SITE_URL}/api/og/page/drafts\\?v=`));
    expect(read(tags, 'og:title')).toEqual(['Drafts | RMH Studios']);
    expect(read(tags, 'twitter:title')).toEqual(['Drafts | RMH Studios']);
    expect(read(tags, 'description')).toEqual(['Posts you have not published.']);
    expect(read(tags, 'og:description')).toEqual(['Posts you have not published.']);
    expect(read(tags, 'og:url')).toEqual([`${SITE_URL}/drafts`]);
    expect(read(tags, 'og:image')).toEqual([card]);
    expect(read(tags, 'twitter:image')).toEqual([card]);
    expect(read(tags, 'robots')).toEqual(['noindex, follow']);
  });

  it("replaces a layout's preview, which TanStack merges in", () => {
    const layout = buildMeta({ title: 'TF2', description: 'The hub.', path: '/tf2' }).filter((m) => !('title' in m));
    const tags = withPagePreview(tagsOf([...layout, ...noindexHead('My HUDs', 'Saved.').meta]), '/tf2/hud-editor/mine');
    expect(read(tags, 'og:title')).toEqual(['My HUDs | RMH Studios']);
    expect(read(tags, 'og:url')).toEqual([`${SITE_URL}/tf2/hud-editor/mine`]);
  });

  it('leaves a page that names its own alone, and a page with no title', () => {
    const named = tagsOf(buildMeta({ title: 'Games', description: 'All of them.', path: '/games' }));
    expect(withPagePreview(named, '/games')).toBe(named);
    const untitled = tagsOf([]);
    expect(withPagePreview(untitled, '/x')).toBe(untitled);
  });
});
