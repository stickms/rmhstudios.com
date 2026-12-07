import { createFileRoute } from '@tanstack/react-router';
import { CellarPage } from '@/components/rebar-rutabaga/CellarPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import baseCss from '@/components/rebar-rutabaga/pages/rr-base.css?url';
import pageCss from '@/components/rebar-rutabaga/pages/rr-cellar.css?url';

const PATH = '/rebar-rutabaga/cellar';

export const Route = createFileRoute('/rebar-rutabaga/cellar')({
  head: () => ({
    meta: buildMeta({
      title: 'The cellar — Rebar & Rutabaga',
      description:
        'Eight pours for nine courses, a juice pairing pressed in the kitchen, and 1,400 bottles kept at 11 °C in the foundry’s old oil store.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: baseCss }, { rel: 'stylesheet', href: pageCss }],
  }),
  component: CellarPage,
});
