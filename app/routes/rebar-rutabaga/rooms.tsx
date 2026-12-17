import { createFileRoute } from '@tanstack/react-router';
import { RoomsPage } from '@/components/rebar-rutabaga/RoomsPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import baseCss from '@/components/rebar-rutabaga/pages/rr-base.css?url';
import pageCss from '@/components/rebar-rutabaga/pages/rr-rooms.css?url';
// The page's own clashing faces (Cinzel Decorative, Syncopate, Codystar). The sheet is `font-display: optional`, so
// the faces on the first screen are preloaded: the title (Cinzel Decorative 900), the labels (Syncopate 700) and the
// star ticker (Codystar). Reading text, the plan's labels and the table stay Alegreya and DM Mono, from the shell.
import faceSheet from '@/app/fonts/rr-rooms.css?url';
import cinzelFace from '@/app/fonts/vendor/@fontsource/cinzel-decorative/files/cinzel-decorative-latin-900-normal.woff2?url';
import syncopateFace from '@/app/fonts/vendor/@fontsource/syncopate/files/syncopate-latin-700-normal.woff2?url';
import codystarFace from '@/app/fonts/vendor/@fontsource/codystar/files/codystar-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

const PATH = '/rebar-rutabaga/rooms';

export const Route = createFileRoute('/rebar-rutabaga/rooms')({
  head: () => ({
    meta: buildMeta({
      title: 'The rooms — Rebar & Rutabaga',
      description:
        'The weighbridge, the foundry hall under twenty-four bulbs at nine per cent, the calcium bath behind glass and the pattern shop.',
      path: PATH,
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: baseCss },
      { rel: 'stylesheet', href: faceSheet },
      { rel: 'stylesheet', href: pageCss },
      preloadFont(cinzelFace),
      preloadFont(syncopateFace),
      preloadFont(codystarFace),
    ],
  }),
  component: RoomsPage,
});
