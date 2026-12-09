/**
 * /news/stories/$slug — a news story timeline (L5): related articles clustered
 * into one dated sequence by an admin, with auto-suggested candidates found by
 * tag overlap and (when configured) embeddings.
 */

import { createFileRoute, notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { StoryTimeline } from '@/components/reading/StoryTimeline';
import { getStoryPage } from '@/lib/reading/stories.server';
import { buildCanonical, buildMeta, ogCardPath, SITE_URL } from '@/lib/seo';

const fetchStory = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(async ({ data: slug }) => {
    const story = await getStoryPage(slug);
    if (!story) throw notFound();
    return story;
  });

export const Route = createFileRoute('/_site/news/stories/$slug')({
  loader: ({ params }) => fetchStory({ data: params.slug }),
  head: ({ loaderData, params }) => ({
    meta: buildMeta({
      title: `${loaderData?.title ?? 'Story'} | RMH News`,
      description: loaderData?.summary || 'A timeline of related stories from RMH News.',
      path: `/news/stories/${params.slug}`,
      // The story's own card: how many articles, and how far back the timeline goes.
      image: loaderData ? ogCardPath('story', params.slug) : undefined,
    }),
    links: [
      buildCanonical(`/news/stories/${params.slug}`),
      {
        rel: 'alternate',
        type: 'application/rss+xml',
        title: `${loaderData?.title ?? 'Story'} | RMH News`,
        href: `${SITE_URL}/news/stories/${params.slug}/rss.xml`,
      },
    ],
  }),
  component: StoryPage,
});

function StoryPage() {
  const story = Route.useLoaderData();
  return <StoryTimeline story={story} />;
}
