import { createFileRoute } from '@tanstack/react-router';
import SourcesPage from '@/components/rmh-research/SourcesPage';
import sourcesCss from '@/components/rmh-research/pages/sources.css?url';
import { sourcesQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research/sources';

// The sources and credits sheet: its state is read from Redis only (no outbound call), so the server renders it whole.
// `/rmh-research/credits` answers 301 to its `#credits` part.
export const Route = createFileRoute('/rmh-research/sources')({
  head: () => ({
    meta: buildMeta({
      title: 'Sources and credits | RMH Research',
      description:
        'The open indexes behind RMH Research, what each one gives, its licence and its state today, and the faces, code and pictures credited on the site.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: sourcesCss }],
  }),
  loader: ({ context }) => prefetchRouteQuery(context.queryClient, sourcesQueryOptions()),
  component: SourcesPage,
});
