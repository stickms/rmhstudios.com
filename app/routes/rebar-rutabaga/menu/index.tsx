import { createFileRoute } from '@tanstack/react-router';
import { MenuPage } from '@/components/rebar-rutabaga/MenuPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import baseCss from '@/components/rebar-rutabaga/pages/rr-base.css?url';
import pageCss from '@/components/rebar-rutabaga/pages/rr-menu.css?url';
import fontCss from '@/app/fonts/rebar-menu.css?url';
import plateFace from '@/app/fonts/vendor/@fontsource-variable/kode-mono/files/kode-mono-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

const PATH = '/rebar-rutabaga/menu';

export const Route = createFileRoute('/rebar-rutabaga/menu/')({
  head: () => ({
    meta: buildMeta({
      title: 'The menu — Rebar & Rutabaga',
      description:
        'Nine courses, every one set into a sphere: birch-sap caviar to a 400-day rutabaga to gravel you can eat. 1,450 kronor; wine pairing 950, juice 650.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: baseCss }, { rel: 'stylesheet', href: pageCss }, { rel: 'stylesheet', href: fontCss }, preloadFont(plateFace)],
  }),
  component: MenuPage,
});
