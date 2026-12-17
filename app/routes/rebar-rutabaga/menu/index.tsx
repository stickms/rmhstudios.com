import { createFileRoute } from '@tanstack/react-router';
import { MenuPage } from '@/components/rebar-rutabaga/MenuPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import baseCss from '@/components/rebar-rutabaga/pages/rr-base.css?url';
import pageCss from '@/components/rebar-rutabaga/pages/rr-menu.css?url';
// The menu's own clashing faces (Shrikhand, Major Mono Display, Bodoni Moda); the first screen's title is Shrikhand.
import menuFonts from '@/app/fonts/rr-menu.css?url';
import titleFace from '@/app/fonts/vendor/@fontsource/shrikhand/files/shrikhand-latin-400-normal.woff2?url';
// The faces are font-display: optional, so the two that carry every label and table row are preloaded too, or a slow
// first visit keeps the fallback for the whole view.
import nameFace from '@/app/fonts/vendor/@fontsource-variable/bodoni-moda/files/bodoni-moda-latin-opsz-italic.woff2?url';
import monoFace from '@/app/fonts/vendor/@fontsource/major-mono-display/files/major-mono-display-latin-400-normal.woff2?url';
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
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: menuFonts },
      { rel: 'stylesheet', href: baseCss },
      { rel: 'stylesheet', href: pageCss },
      preloadFont(titleFace),
      preloadFont(nameFace),
      preloadFont(monoFace),
    ],
  }),
  component: MenuPage,
});
