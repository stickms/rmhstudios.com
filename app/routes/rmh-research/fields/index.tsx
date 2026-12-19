import { createFileRoute } from '@tanstack/react-router';
import FieldsPlace from '@/components/rmh-research/places/FieldsPlace';
import fieldsCss from '@/components/rmh-research/pages/fields.css?url';
import { pulseQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research/fields';

export const Route = createFileRoute('/rmh-research/fields/')({
  head: () => ({
    meta: buildMeta({
      title: 'Fields | RMH Research',
      description:
        'All 26 fields of science, filed in four domains: physical sciences, life sciences, health sciences and social sciences. Open one to see what it is citing now.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: fieldsCss }],
  }),
  loader: ({ context }) => prefetchRouteQuery(context.queryClient, pulseQueryOptions()),
  component: FieldsPlace,
});
