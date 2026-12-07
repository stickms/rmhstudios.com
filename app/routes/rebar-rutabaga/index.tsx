import { createFileRoute } from '@tanstack/react-router';
import { HomePage } from '@/components/rebar-rutabaga/HomePage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { jsonLdScript, restaurantSchema } from '@/lib/schema';
import { MENU_PRICE_SEK } from '@/lib/rebar-rutabaga/prices';

const PATH = '/rebar-rutabaga';

export const Route = createFileRoute('/rebar-rutabaga/')({
  head: () => ({
    meta: buildMeta({
      title: 'Rebar & Rutabaga | Nine spherified courses in a Göteborg rebar foundry',
      description:
        'Molecular gastronomy in a decommissioned 1963 rebar foundry. Nine courses, every one a sphere, under twenty-four bulbs at nine per cent. Two stars.',
      path: PATH,
    }),
    links: [buildCanonical(PATH)],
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
