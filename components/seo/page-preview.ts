/**
 * The link preview of a page whose `head()` gave none.
 *
 * A route overrides the tags of the routes above it one name at a time, so a head with only a `<title>` (settings,
 * drafts, the sign-in page) kept the `og:title`, description and card of the root or of its layout: 60 pages unfurled as
 * the home page and 11 as their section's (2026-12-28). Every page has a title, so the rest follows from it, here, where the tags are rendered.
 *
 * A head built by `buildMeta` names all of this itself and is returned untouched.
 */
import type { RouterManagedTag } from '@tanstack/react-router';
import { cardImageForPath } from '@/lib/og/static-card-index';
import { ROOT_META } from '@/lib/root-head';
import { SITE_URL, absoluteUrl } from '@/lib/seo';

const SITE_TITLE = ROOT_META.find((m) => m.title)?.title;

const keyOf = (tag: RouterManagedTag) => tag.attrs?.property ?? tag.attrs?.name;
const contentOf = (tags: readonly RouterManagedTag[], key: string) =>
  tags.find((t) => t.tag === 'meta' && keyOf(t) === key)?.attrs?.content as string | undefined;

export function withPagePreview(tags: RouterManagedTag[], path: string): RouterManagedTag[] {
  const title = tags.find((t) => t.tag === 'title')?.children;
  // `buildMeta` writes one title to both. A different `og:title` came from a route above: the root, or a layout.
  if (!title || title === SITE_TITLE || contentOf(tags, 'og:title') === title) return tags;

  const description = contentOf(tags, 'description');
  const image = absoluteUrl(cardImageForPath(path));
  const preview: Record<string, string> = {
    'og:title': title,
    ...(description ? { 'og:description': description } : {}),
    'og:url': SITE_URL + path,
    'og:image': image,
    'og:image:alt': title,
    'twitter:card': 'summary_large_image',
    'twitter:title': title,
    ...(description ? { 'twitter:description': description } : {}),
    'twitter:image': image,
  };
  return [
    ...tags.filter((t) => t.tag !== 'meta' || !(String(keyOf(t)) in preview)),
    ...Object.entries(preview).map(
      ([key, content]): RouterManagedTag => ({
        tag: 'meta',
        attrs: { [key.startsWith('og:') ? 'property' : 'name']: key, content },
      }),
    ),
  ];
}
