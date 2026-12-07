import { createFileRoute } from '@tanstack/react-router';
import { RoomsPage } from '@/components/rebar-rutabaga/RoomsPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import baseCss from '@/components/rebar-rutabaga/pages/rr-base.css?url';
import pageCss from '@/components/rebar-rutabaga/pages/rr-rooms.css?url';
import fontCss from '@/app/fonts/rebar-rooms.css?url';
import face from '@/app/fonts/vendor/@fontsource-variable/josefin-sans/files/josefin-sans-latin-wght-normal.woff2?url';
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
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: baseCss }, { rel: 'stylesheet', href: pageCss }, { rel: 'stylesheet', href: fontCss }, preloadFont(face)],
  }),
  component: RoomsPage,
});
