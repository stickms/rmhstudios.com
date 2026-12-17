import { createFileRoute } from '@tanstack/react-router';
import { KitchenPage } from '@/components/rebar-rutabaga/KitchenPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import baseCss from '@/components/rebar-rutabaga/pages/rr-base.css?url';
import pageCss from '@/components/rebar-rutabaga/pages/rr-kitchen.css?url';
// The page's own clashing faces (Rye, Bowlby One, Courier Prime). The sheet is `font-display: optional`, so the three
// faces on the first screen are preloaded: the title (Rye), the docket numbers and stamps (Bowlby One) and the ticker
// (Courier Prime). Reading text, times and the tables stay Alegreya, from the shell.
import faceSheet from '@/app/fonts/rr-kitchen.css?url';
import ryeFace from '@/app/fonts/vendor/@fontsource/rye/files/rye-latin-400-normal.woff2?url';
import bowlbyFace from '@/app/fonts/vendor/@fontsource/bowlby-one/files/bowlby-one-latin-400-normal.woff2?url';
import courierFace from '@/app/fonts/vendor/@fontsource/courier-prime/files/courier-prime-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

const PATH = '/rebar-rutabaga/kitchen';

export const Route = createFileRoute('/rebar-rutabaga/kitchen')({
  head: () => ({
    meta: buildMeta({
      title: 'The kitchen — Rebar & Rutabaga',
      description:
        'Six ways to set a liquid into a sphere, the brigade that does it nine times a guest, and the producers who send what goes in.',
      path: PATH,
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: baseCss },
      { rel: 'stylesheet', href: faceSheet },
      { rel: 'stylesheet', href: pageCss },
      preloadFont(ryeFace),
      preloadFont(bowlbyFace),
      preloadFont(courierFace),
    ],
  }),
  component: KitchenPage,
});
