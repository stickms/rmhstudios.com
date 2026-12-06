/**
 * RMH PMC newsroom data: the blog posts whose `business` is `rmh-pmc`.
 * Server functions only; the post body is fetched for the article page alone.
 */
import { notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { getPostBySlug, getPostsByBusiness } from '@/lib/blog';

export const PMC_BUSINESS = 'rmh-pmc';

export interface PmcPostSummary {
  slug: string;
  title: string;
  date: string;
  description: string;
  image?: string;
}

export interface PmcPost extends PmcPostSummary {
  content: string;
  business: string;
}

/** A post outside the PMC newsroom is a 404, never another business's page. */
export function assertPmcPost<T extends { business?: unknown }>(post: T): T {
  if (post.business !== PMC_BUSINESS) throw notFound();
  return post;
}

// Plain checks rather than zod: a server function's validator ships in the
// client bundle with the route, and these routes sit in the entry every page loads.
function parsePostsInput(input: unknown): { limit?: number } {
  const limit = (input as { limit?: unknown } | null | undefined)?.limit;
  if (limit === undefined) return {};
  if (typeof limit !== 'number' || !Number.isInteger(limit) || limit < 1 || limit > 50) {
    throw new Error('limit must be an integer from 1 to 50');
  }
  return { limit };
}

function isSlug(input: unknown): input is string {
  return typeof input === 'string' && input.length >= 1 && input.length <= 200;
}

export const fetchPmcPosts = createServerFn({ method: 'GET' })
  .validator(parsePostsInput)
  .handler(async ({ data }): Promise<PmcPostSummary[]> => {
    const rows = await getPostsByBusiness(PMC_BUSINESS, ['slug', 'title', 'date', 'description', 'image'], data.limit);
    return rows.map((r) => ({
      slug: r.slug as string,
      title: r.title as string,
      date: r.date as string,
      description: (r.description as string) ?? '',
      ...(r.image ? { image: r.image as string } : {}),
    }));
  });

export const fetchPmcPost = createServerFn({ method: 'GET' })
  .validator((input: unknown) => {
    if (!isSlug(input)) throw notFound();
    return input;
  })
  .handler(async ({ data: slug }): Promise<PmcPost> => {
    let post: Awaited<ReturnType<typeof getPostBySlug>>;
    try {
      post = await getPostBySlug(slug, ['title', 'date', 'description', 'content', 'image', 'business']);
    } catch {
      throw notFound();
    }
    assertPmcPost(post);
    return {
      slug,
      title: post.title as string,
      date: post.date as string,
      description: (post.description as string) ?? '',
      content: post.content as string,
      business: PMC_BUSINESS,
      ...(post.image ? { image: post.image as string } : {}),
    };
  });
