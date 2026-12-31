/**
 * What the Rust page of /blog/$slug is drawn from. Server-only. It reads the post the way the React loader does, and
 * works out here, with the React page's own functions, what that page works out in the browser.
 */
import { ADSENSE_CLIENT_ID, slotIdFor } from '@/lib/ads/adsense';
import { getPostBySlug } from '@/lib/blog';
import type { BlogPage } from '@/lib/blog/blog-page.contract';
import { withImageSizes } from '@/lib/blog/image-sizes.server';
import { getBusiness } from '@/lib/businesses';
import { buildGlossaryMatcher, findGlossaryMatches } from '@/lib/reading/glossary';
import { extractFootnotes } from '@/lib/reading/footnotes';
import { getDocBundle } from '@/lib/reading/highlights.server';
import { extractOutline } from '@/lib/reading/outline';
import { readingTimeMinutes } from '@/lib/reading-time';
import { articleSchema } from '@/lib/schema';
import { ogCardPath } from '@/lib/seo';

const FIELDS = ['title', 'date', 'description', 'content', 'image', 'tags', 'announcement', 'business'];

export async function loadBlogPage(slug: string): Promise<BlogPage | null> {
  let post: Awaited<ReturnType<typeof getPostBySlug>>;
  try {
    post = await getPostBySlug(slug, FIELDS);
  } catch {
    return null;
  }
  const title = String(post.title ?? '');
  const date = String(post.date ?? '');
  const description = String(post.description ?? '');
  const content = await withImageSizes(String(post.content ?? ''));
  const image = typeof post.image === 'string' && post.image ? post.image : null;
  const announcement = post.announcement === true;
  const { body, notes } = extractFootnotes(content);
  const bundle = await getDocBundle('blog', slug, null);
  // Only a term these words name needs React's popovers: the glossary is one list for every Log.
  const matcher = buildGlossaryMatcher(bundle.glossary);
  const linked = !!matcher && findGlossaryMatches(content, matcher, new Set()).length > 0;
  return {
    title,
    date,
    description,
    body,
    notes,
    outline: extractOutline(body),
    minutes: readingTimeMinutes(content),
    tags: Array.isArray(post.tags) ? post.tags : [],
    announcement,
    businessName: announcement ? getBusiness(typeof post.business === 'string' ? post.business : null).name : null,
    cover: image,
    image: { url: image ?? ogCardPath('blog', slug), card: !image },
    jsonLd: articleSchema({
      title,
      description,
      datePublished: date,
      path: `/blog/${slug}`,
      type: 'BlogPosting',
    }) as Record<string, unknown>,
    react:
      (ADSENSE_CLIENT_ID !== '' && slotIdFor('article-end') !== '') ||
      linked ||
      bundle.popular.length > 0 ||
      bundle.publicNotes.length > 0,
  };
}
