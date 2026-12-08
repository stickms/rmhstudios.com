import { createFileRoute } from '@tanstack/react-router';
import { RoomsPage } from '@/components/rebar-rutabaga/RoomsPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import baseCss from '@/components/rebar-rutabaga/pages/rr-base.css?url';
import pageCss from '@/components/rebar-rutabaga/pages/rr-rooms.css?url';

const PATH = '/rebar-rutabaga/rooms';

export const Route = createFileRoute('/rebar-rutabaga/rooms')({
  head: () => ({
    meta: buildMeta({
      title: 'The rooms — Rebar & Rutabaga',
      description:
        'The weighbridge, the foundry hall under twenty-four bulbs at nine per cent, the calcium bath behind glass and the pattern shop.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: baseCss }, { rel: 'stylesheet', href: pageCss }],
  }),
  component: RoomsPage,
});
