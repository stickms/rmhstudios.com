import { createFileRoute } from '@tanstack/react-router';
import SourcesPage from '@/components/rmh-research/SourcesPage';
import fieldsCss from '@/components/rmh-research/pages/fields.css?url';
import { sourcesQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research/sources';

// The sources page is drawn on the fields page's recipe, so it shares that page's sheet. Its state is read from Redis
// only (no outbound call), so the server renders it whole.
export const Route = createFileRoute('/rmh-research/sources')({
  head: () => ({
    meta: buildMeta({
      title: 'Sources | RMH Research',
      description: 'The open indexes behind RMH Research, what each one gives, its licence and its state today.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: fieldsCss }],
  }),
  loader: ({ context }) => prefetchRouteQuery(context.queryClient, sourcesQueryOptions()),
  component: SourcesPage,
});
