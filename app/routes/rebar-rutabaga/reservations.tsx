import { createFileRoute } from '@tanstack/react-router';
import { ReservationsPage } from '@/components/rebar-rutabaga/ReservationsPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import baseCss from '@/components/rebar-rutabaga/pages/rr-base.css?url';
import pageCss from '@/components/rebar-rutabaga/pages/rr-reservations.css?url';
import fontCss from '@/app/fonts/rebar-reservations.css?url';
import dateFace from '@/app/fonts/vendor/@fontsource-variable/bitter/files/bitter-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

const PATH = '/rebar-rutabaga/reservations';

export const Route = createFileRoute('/rebar-rutabaga/reservations')({
  head: () => ({
    meta: buildMeta({
      title: 'Reservations — Rebar & Rutabaga',
      description: 'Take a table: two seatings a night, Wednesday to Saturday, 1,450 kronor a guest. Bookings open on the first of each month for the month after next.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: baseCss }, { rel: 'stylesheet', href: pageCss }, { rel: 'stylesheet', href: fontCss }, preloadFont(dateFace)],
  }),
  component: ReservationsPage,
});
