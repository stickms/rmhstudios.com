import { createFileRoute } from '@tanstack/react-router';
import { PrivateDiningPage } from '@/components/rebar-rutabaga/PrivateDiningPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import baseCss from '@/components/rebar-rutabaga/pages/rr-base.css?url';
import pageCss from '@/components/rebar-rutabaga/pages/rr-private.css?url';
// The page's own clashing faces (Pinyon Script, UnifrakturCook, Rubik Beastly). The sheet is `font-display: optional`,
// so the faces on the first screen are preloaded: the title (UnifrakturCook), the kicker and letterhead (Pinyon Script)
// and the stamps and ransom words (Rubik Beastly). Reading text stays Alegreya, from the shell.
import faceSheet from '@/app/fonts/rr-private.css?url';
import frakturFace from '@/app/fonts/vendor/@fontsource/unifrakturcook/files/unifrakturcook-latin-700-normal.woff2?url';
import pinyonFace from '@/app/fonts/vendor/@fontsource/pinyon-script/files/pinyon-script-latin-400-normal.woff2?url';
import beastlyFace from '@/app/fonts/vendor/@fontsource/rubik-beastly/files/rubik-beastly-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

const PATH = '/rebar-rutabaga/private-dining';

export const Route = createFileRoute('/rebar-rutabaga/private-dining')({
  head: () => ({
    meta: buildMeta({
      title: 'Private dining — Rebar & Rutabaga',
      description:
        'The pattern shop seats ten at one steel table; the whole foundry hall seats twenty-two on Tuesdays, when the room is otherwise dark.',
      path: PATH,
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: baseCss },
      { rel: 'stylesheet', href: faceSheet },
      { rel: 'stylesheet', href: pageCss },
      preloadFont(frakturFace),
      preloadFont(pinyonFace),
      preloadFont(beastlyFace),
    ],
  }),
  component: PrivateDiningPage,
});
