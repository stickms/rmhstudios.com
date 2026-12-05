/**
 * RMH PMC newsroom data: the blog posts whose `business` is `rmh-pmc`.
 * Server functions only; the post body is fetched for the article page alone.
 */
import { notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { z } from 'zod';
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

const PostsInput = z.object({ limit: z.number().int().min(1).max(50).optional() });
const SlugInput = z.string().min(1).max(200);

export const fetchPmcPosts = createServerFn({ method: 'GET' })
  .validator((input: unknown) => PostsInput.parse(input ?? {}))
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
    const slug = SlugInput.safeParse(input);
    if (!slug.success) throw notFound();
    return slug.data;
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
