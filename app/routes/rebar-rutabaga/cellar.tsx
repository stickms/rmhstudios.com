import { createFileRoute } from '@tanstack/react-router';
import { CellarPage } from '@/components/rebar-rutabaga/CellarPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import baseCss from '@/components/rebar-rutabaga/pages/rr-base.css?url';
import pageCss from '@/components/rebar-rutabaga/pages/rr-cellar.css?url';
import fontCss from '@/app/fonts/rebar-cellar.css?url';
import face from '@/app/fonts/vendor/@fontsource/gilda-display/files/gilda-display-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

const PATH = '/rebar-rutabaga/cellar';

export const Route = createFileRoute('/rebar-rutabaga/cellar')({
  head: () => ({
    meta: buildMeta({
      title: 'The cellar — Rebar & Rutabaga',
      description:
        'Eight pours for nine courses, a juice pairing pressed in the kitchen, and 1,400 bottles kept at 11 °C in the foundry’s old oil store.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: baseCss }, { rel: 'stylesheet', href: pageCss }, { rel: 'stylesheet', href: fontCss }, preloadFont(face)],
  }),
  component: CellarPage,
});
