import { createFileRoute } from '@tanstack/react-router';
import { RoomsPage } from '@/components/rebar-rutabaga/RoomsPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rebar-rutabaga/rooms';

export const Route = createFileRoute('/rebar-rutabaga/rooms')({
  head: () => ({
    meta: buildMeta({
      title: 'The rooms — Rebar & Rutabaga',
      description: 'The weighbridge, the foundry hall under twenty-four bulbs at nine per cent, the calcium bath behind glass and the pattern shop.',
      path: PATH,
    }),
    links: [buildCanonical(PATH)],
  }),
  component: RoomsPage,
});
