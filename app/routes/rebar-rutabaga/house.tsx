import { createFileRoute } from '@tanstack/react-router';
import { HousePage } from '@/components/rebar-rutabaga/HousePage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import baseCss from '@/components/rebar-rutabaga/pages/rr-base.css?url';
import pageCss from '@/components/rebar-rutabaga/pages/rr-house.css?url';
// The page's own clashing faces (Monoton, VT323, Abril Fatface). The sheet is `font-display: optional`, so all three
// are preloaded: the years (Monoton), the ticker and ticket stubs (VT323) and the title (Abril Fatface) are on the first
// screen, and a face that misses the first paint would not be used for the visit at all. Reading text stays Alegreya.
import faceSheet from '@/app/fonts/rr-house.css?url';
import neonFace from '@/app/fonts/vendor/@fontsource/monoton/files/monoton-latin-400-normal.woff2?url';
import termFace from '@/app/fonts/vendor/@fontsource/vt323/files/vt323-latin-400-normal.woff2?url';
import fatFace from '@/app/fonts/vendor/@fontsource/abril-fatface/files/abril-fatface-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

const PATH = '/rebar-rutabaga/house';

export const Route = createFileRoute('/rebar-rutabaga/house')({
  head: () => ({
    meta: buildMeta({
      title: 'The house — Rebar & Rutabaga',
      description:
        'A 1963 rebar foundry in Göteborg that bent steel for thirty-five years, now a two-star kitchen that sets every course into a sphere.',
      path: PATH,
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: baseCss },
      { rel: 'stylesheet', href: faceSheet },
      { rel: 'stylesheet', href: pageCss },
      preloadFont(fatFace),
      preloadFont(neonFace),
      preloadFont(termFace),
    ],
  }),
  component: HousePage,
});
