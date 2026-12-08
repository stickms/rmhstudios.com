import { createFileRoute } from '@tanstack/react-router';
import { HousePage } from '@/components/rebar-rutabaga/HousePage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import baseCss from '@/components/rebar-rutabaga/pages/rr-base.css?url';
import pageCss from '@/components/rebar-rutabaga/pages/rr-house.css?url';

const PATH = '/rebar-rutabaga/house';

export const Route = createFileRoute('/rebar-rutabaga/house')({
  head: () => ({
    meta: buildMeta({
      title: 'The house — Rebar & Rutabaga',
      description:
        'A 1963 rebar foundry in Göteborg that bent steel for thirty-five years, now a two-star kitchen that sets every course into a sphere.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: baseCss }, { rel: 'stylesheet', href: pageCss }],
  }),
  component: HousePage,
});
