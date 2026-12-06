import { createFileRoute } from '@tanstack/react-router';
import { DealPage } from '@/components/rmh-capital/DealPage';
import { isDealId } from '@/lib/rmh-capital/ids';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

// The head copy and the id check live in a lazy chunk (lib/rmh-capital/meta.ts),
// loaded here with import(): what a route module touches at its top level lands
// in the entry bundle every page loads. An unknown id throws notFound(),
// which the layout renders inside the microsite.
export const Route = createFileRoute('/rmh-capital/deals/$id')({
  loader: ({ params }) => import('@/lib/rmh-capital/meta').then((m) => m.capitalHead('deal', params.id)),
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
  component: DealPageRoute,
});

function DealPageRoute() {
  const { id } = Route.useParams();
  return isDealId(id) ? <DealPage key={id} id={id} /> : null;
}
