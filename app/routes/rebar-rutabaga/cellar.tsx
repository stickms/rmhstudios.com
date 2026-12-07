import { createFileRoute } from '@tanstack/react-router';
import { CellarPage } from '@/components/rebar-rutabaga/CellarPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rebar-rutabaga/cellar';

export const Route = createFileRoute('/rebar-rutabaga/cellar')({
  head: () => ({
    meta: buildMeta({
      title: 'The cellar — Rebar & Rutabaga',
      description: 'Eight pours for nine courses, a juice pairing pressed in the kitchen, and 1,400 bottles kept at 11 °C in the foundry’s old oil store.',
      path: PATH,
    }),
    links: [buildCanonical(PATH)],
  }),
  component: CellarPage,
});
