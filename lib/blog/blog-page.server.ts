/**
 * What the Rust page of /blog/$slug is drawn from. Server-only. It reads the post the way the React loader does, and
 * works out here, with the React page's own functions, what that page works out in the browser.
 */
import { getPostBySlug } from '@/lib/blog';
import type { BlogPage } from '@/lib/blog/blog-page.contract';
import { withImageSizes } from '@/lib/blog/image-sizes.server';
import { getBusiness } from '@/lib/businesses';
import { listGlossary } from '@/lib/reading/glossary.server';
import { articleSchema } from '@/lib/schema';
import { ogCardPath } from '@/lib/seo';

const FIELDS = ['title', 'date', 'description', 'content', 'image', 'tags', 'announcement', 'business', 'status'];

/** `admin` is the session's: only an admin is shown a draft or scheduled Log, as the React loader has it. */
export async function loadBlogPage(slug: string, admin: boolean): Promise<BlogPage | null> {
  let post: Awaited<ReturnType<typeof getPostBySlug>>;
  try {
    post = await getPostBySlug(slug, FIELDS, { admin });
  } catch {
    return null;
  }
  const title = String(post.title ?? '');
  const date = String(post.date ?? '');
  const description = String(post.description ?? '');
  const image = typeof post.image === 'string' && post.image ? post.image : null;
  const announcement = post.announcement === true;
  return {
    title,
    date,
    description,
    content: await withImageSizes(String(post.content ?? '')),
    glossary: await listGlossary(),
    status: post.status === 'draft' || post.status === 'scheduled' ? post.status : 'published',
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
  };
}
