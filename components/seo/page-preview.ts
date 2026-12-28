/**
 * The link preview of a page whose `head()` gave none.
 *
 * A route overrides the tags of the routes above it one name at a time, so a head with only a `<title>` (settings,
 * drafts, the sign-in page) kept the `og:title`, description and card of the root or of its layout: 60 pages unfurled as
 * the home page and 11 as their section's (2026-12-28). Every page has a title, so
 * the rest follows from it, here, where the tags are rendered.
 *
 * A head built by `buildMeta` names all of this itself and is returned untouched.
 */
import type { RouterManagedTag } from '@tanstack/react-router';
import { ROOT_META } from '@/lib/root-head';
import { buildMeta } from '@/lib/seo';

const SITE_TITLE = ROOT_META.find((m) => m.title)?.title;

const keyOf = (attrs: RouterManagedTag['attrs']): string | undefined => attrs?.property ?? attrs?.name;

export function withPagePreview(tags: RouterManagedTag[], path: string): RouterManagedTag[] {
  const contentOf = (key: string) => tags.find((t) => t.tag === 'meta' && keyOf(t.attrs) === key)?.attrs?.content;
  const title = tags.find((t) => t.tag === 'title')?.children;
  // `buildMeta` writes one title to both. A different `og:title` came from a route above: the root, or a layout.
  if (!title || title === SITE_TITLE || contentOf('og:title') === title) return tags;

  const description = contentOf('description');
  const preview = buildMeta({ title, description, path }).filter(
    (attrs) => /^(og|twitter):/.test(keyOf(attrs) ?? '') && attrs.content,
  );
  const keys = new Set(preview.map(keyOf));
  return [
    ...tags.filter((t) => t.tag !== 'meta' || !keys.has(keyOf(t.attrs))),
    ...preview.map((attrs): RouterManagedTag => ({ tag: 'meta', attrs })),
  ];
}
