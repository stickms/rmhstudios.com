import { createFileRoute } from '@tanstack/react-router';
import { HomePage } from '@/components/rebar-rutabaga/HomePage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { jsonLdScript, restaurantSchema } from '@/lib/schema';
import { MENU_PRICE_SEK } from '@/lib/rebar-rutabaga/prices';
import baseCss from '@/components/rebar-rutabaga/pages/rr-base.css?url';
import pageCss from '@/components/rebar-rutabaga/pages/rr-index.css?url';
// The page's own clashing faces (Bungee Shade, Rubik Wet Paint, Gloock). The sheet is `font-display: optional`, so all
// three are preloaded: the title's letters (Bungee Shade) and the ticker (Rubik Wet Paint) are on the first screen, and
// a face that misses the first paint would not be used for the visit at all. Reading text stays Alegreya, from the shell.
import faceSheet from '@/app/fonts/rr-index.css?url';
import titleFace from '@/app/fonts/vendor/@fontsource/bungee-shade/files/bungee-shade-latin-400-normal.woff2?url';
import wetFace from '@/app/fonts/vendor/@fontsource/rubik-wet-paint/files/rubik-wet-paint-latin-400-normal.woff2?url';
import posterFace from '@/app/fonts/vendor/@fontsource/gloock/files/gloock-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

const PATH = '/rebar-rutabaga';

export const Route = createFileRoute('/rebar-rutabaga/')({
  head: () => ({
    meta: buildMeta({
      title: 'Rebar & Rutabaga | Nine spherified courses in a Göteborg rebar foundry',
      description:
        'Molecular gastronomy in a decommissioned 1963 rebar foundry. Nine courses, every one a sphere, under twenty-four bulbs at nine per cent. Two stars.',
      path: PATH,
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: baseCss },
      { rel: 'stylesheet', href: faceSheet },
      { rel: 'stylesheet', href: pageCss },
      preloadFont(titleFace),
      preloadFont(wetFace),
      preloadFont(posterFace),
    ],
    scripts: [
      jsonLdScript(
        restaurantSchema({
          name: 'Rebar & Rutabaga',
          description:
            'A molecular-gastronomy tasting room in a 1963 rebar foundry: nine courses, all of them spherified, served on blackened steel under twenty-four bulbs at nine per cent.',
          path: PATH,
          street: 'Verkstadsgatan 4',
          locality: 'Göteborg',
          postalCode: '417 07',
          country: 'SE',
          telephone: '+46 31 18 14 63',
          currency: 'SEK',
          price: MENU_PRICE_SEK,
          cuisine: 'Nordic',
          // Two seatings a night, Wednesday to Saturday: the span the room is occupied.
          hours: ['We,Th,Fr,Sa 17:30-23:35'],
        }),
      ),
    ],
  }),
  component: HomePage,
});
