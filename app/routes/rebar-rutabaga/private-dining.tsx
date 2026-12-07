import { createFileRoute } from '@tanstack/react-router';
import { PrivateDiningPage } from '@/components/rebar-rutabaga/PrivateDiningPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rebar-rutabaga/private-dining';

export const Route = createFileRoute('/rebar-rutabaga/private-dining')({
  head: () => ({
    meta: buildMeta({
      title: 'Private dining — Rebar & Rutabaga',
      description: 'The pattern shop seats ten at one steel table; the whole foundry hall seats twenty-two on Tuesdays, when the room is otherwise dark.',
      path: PATH,
    }),
    links: [buildCanonical(PATH)],
  }),
  component: PrivateDiningPage,
});
