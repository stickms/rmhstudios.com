import { createFileRoute } from '@tanstack/react-router';
import { VisitPage } from '@/components/rebar-rutabaga/VisitPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rebar-rutabaga/visit';

export const Route = createFileRoute('/rebar-rutabaga/visit')({
  head: () => ({
    meta: buildMeta({
      title: 'Visit — Rebar & Rutabaga',
      description: 'Verkstadsgatan 4, Göteborg. How to find the foundry, when the doors open, what to wear, and what the room asks of you.',
      path: PATH,
    }),
    links: [buildCanonical(PATH)],
  }),
  component: VisitPage,
});
