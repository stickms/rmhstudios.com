import { createFileRoute } from '@tanstack/react-router';
import { CellarPage } from '@/components/rebar-rutabaga/CellarPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import baseCss from '@/components/rebar-rutabaga/pages/rr-base.css?url';
import pageCss from '@/components/rebar-rutabaga/pages/rr-cellar.css?url';
// The page's own clashing faces (Pirata One, Rubik Glitch, Nabla). The sheet is `font-display: optional`, so the two
// faces on the first screen are preloaded: the title (Pirata One) and the depth numerals (Rubik Glitch). Nabla only
// draws the gauge readout, which a reader meets after scrolling. Reading text stays Alegreya, from the shell.
import faceSheet from '@/app/fonts/rr-cellar.css?url';
import pirataFace from '@/app/fonts/vendor/@fontsource/pirata-one/files/pirata-one-latin-400-normal.woff2?url';
import glitchFace from '@/app/fonts/vendor/@fontsource/rubik-glitch/files/rubik-glitch-latin-400-normal.woff2?url';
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
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: baseCss },
      { rel: 'stylesheet', href: faceSheet },
      { rel: 'stylesheet', href: pageCss },
      preloadFont(pirataFace),
      preloadFont(glitchFace),
    ],
  }),
  component: CellarPage,
});
