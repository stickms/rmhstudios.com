import { createFileRoute } from '@tanstack/react-router';
import { ArticlePage } from '@/components/rmh-capital/ArticlePage';
import { isInsightSlug } from '@/lib/rmh-capital/ids';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

// The head copy and the id check live in a lazy chunk (lib/rmh-capital/meta.ts),
// loaded here with import(): what a route module touches at its top level lands
// in the entry bundle every page loads. An unknown slug throws notFound(),
// which the layout renders inside the microsite.
export const Route = createFileRoute('/rmh-capital/insights/$slug')({
  loader: ({ params }) => import('@/lib/rmh-capital/meta').then((m) => m.capitalHead('insight', params.slug)),
  head: ({ loaderData }) =>
    loaderData
      ? {
          meta: buildMeta({
            title: `${loaderData.title} — RMH Capital`,
            description: loaderData.description,
            path: loaderData.path,
            image: ogCardPath('section', 'rmh-capital'),
          }),
          links: [buildCanonical(loaderData.path)],
        }
      : {},
  component: ArticlePageRoute,
});

function ArticlePageRoute() {
  const { slug } = Route.useParams();
  return isInsightSlug(slug) ? <ArticlePage key={slug} slug={slug} /> : null;
}
