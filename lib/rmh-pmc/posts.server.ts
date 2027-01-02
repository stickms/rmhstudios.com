/**
 * The newsroom's reads, for the endpoints the Rust pages ask (`./api/`): the blog posts whose `business` is `rmh-pmc`.
 * Server-only.
 */
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import ReactMarkdown from 'react-markdown';
import { getPostBySlug, getPostsByBusiness } from '@/lib/blog';
import type { PmcPostSummary, PmcStatement } from '@/lib/rmh-pmc/posts.contract';
import { articleSchema } from '@/lib/schema';
import { ogCardPath } from '@/lib/seo';

const BUSINESS = 'rmh-pmc';

interface PmcPost extends PmcPostSummary {
  content: string;
  /** A newsroom-only release has no /blog/<slug> page, so the newsroom page is its canonical address. */
  newsroomOnly: boolean;
}

export async function listPmcPosts(limit?: number): Promise<PmcPostSummary[]> {
  const rows = await getPostsByBusiness(BUSINESS, ['slug', 'title', 'date', 'description', 'image'], limit);
  return rows.map((r) => ({
    slug: r.slug as string,
    title: r.title as string,
    date: r.date as string,
    description: (r.description as string) ?? '',
    ...(r.image ? { image: r.image as string } : {}),
  }));
}

/** A live post of this newsroom; null for no such post and for another business's. */
async function findPmcPost(slug: string): Promise<PmcPost | null> {
  let post: Awaited<ReturnType<typeof getPostBySlug>>;
  try {
    post = await getPostBySlug(slug, ['title', 'date', 'description', 'content', 'image', 'business', 'newsroomOnly'], {
      newsroom: true,
    });
  } catch {
    return null;
  }
  if (post.business !== BUSINESS) return null;
  return {
    slug,
    title: post.title as string,
    date: post.date as string,
    description: (post.description as string) ?? '',
    content: post.content as string,
    newsroomOnly: post.newsroomOnly === true,
    ...(post.image ? { image: post.image as string } : {}),
  };
}

/** The post as its page shows it, with what its head says. */
export async function pmcStatement(slug: string): Promise<PmcStatement | null> {
  const post = await findPmcPost(slug);
  if (!post) return null;
  const canonicalPath = post.newsroomOnly ? `/rmh-pmc/newsroom/${slug}` : `/blog/${slug}`;
  return {
    title: post.title,
    date: post.date,
    description: post.description,
    // The page title is the one h1; a body heading `#` becomes an h2. Raw HTML stays text.
    html: renderToStaticMarkup(createElement(ReactMarkdown, { components: { h1: 'h2' } }, post.content)),
    canonicalPath,
    shareImage: post.image || ogCardPath('blog', slug),
    hasPicture: Boolean(post.image),
    jsonLd: articleSchema({
      title: post.title,
      description: post.description,
      datePublished: post.date,
      path: canonicalPath,
      type: 'BlogPosting',
    }),
  };
}
