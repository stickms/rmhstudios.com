import { createFileRoute } from '@tanstack/react-router';
import { KitchenPage } from '@/components/rebar-rutabaga/KitchenPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import baseCss from '@/components/rebar-rutabaga/pages/rr-base.css?url';
import pageCss from '@/components/rebar-rutabaga/pages/rr-kitchen.css?url';

const PATH = '/rebar-rutabaga/kitchen';

export const Route = createFileRoute('/rebar-rutabaga/kitchen')({
  head: () => ({
    meta: buildMeta({
      title: 'The kitchen — Rebar & Rutabaga',
      description:
        'Six ways to set a liquid into a sphere, the brigade that does it nine times a guest, and the producers who send what goes in.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: baseCss }, { rel: 'stylesheet', href: pageCss }],
  }),
  component: KitchenPage,
});
