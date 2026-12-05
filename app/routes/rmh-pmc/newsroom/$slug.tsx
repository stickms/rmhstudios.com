import { createFileRoute } from '@tanstack/react-router';
import { ArticlePage } from '@/components/rmh-pmc/ArticlePage';
import { fetchPmcPost } from '@/lib/rmh-pmc/newsroom';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';
import { articleSchema, jsonLdScript } from '@/lib/schema';

export const Route = createFileRoute('/rmh-pmc/newsroom/$slug')({
  loader: ({ params }) => fetchPmcPost({ data: params.slug }),
  head: ({ loaderData, params }) => {
    const title = loaderData?.title ?? 'Statement';
    const description = loaderData?.description ?? '';
    const image = loaderData?.image;
    return {
      meta: buildMeta({
        title: `${title} — RMH PMC`,
        description,
        // The article's canonical lives on /blog so the two URLs are not duplicate content.
        path: `/blog/${params.slug}`,
        image: image || ogCardPath('blog', params.slug),
        imageAlt: image ? title : `${title}, a statement from RMH PMC.`,
        imageSize: image ? null : undefined,
        type: 'article',
      }),
      links: [buildCanonical(`/blog/${params.slug}`)],
      scripts: loaderData
        ? [
            jsonLdScript(
              articleSchema({
                title: loaderData.title,
                description: loaderData.description,
                datePublished: loaderData.date,
                path: `/blog/${params.slug}`,
                type: 'BlogPosting',
              }),
            ),
          ]
        : [],
    };
  },
  component: Article,
});

function Article() {
  return <ArticlePage post={Route.useLoaderData()} />;
}
