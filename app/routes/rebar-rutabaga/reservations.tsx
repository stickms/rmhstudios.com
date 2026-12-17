import { createFileRoute } from '@tanstack/react-router';
import { ReservationsPage } from '@/components/rebar-rutabaga/ReservationsPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import baseCss from '@/components/rebar-rutabaga/pages/rr-base.css?url';
import pageCss from '@/components/rebar-rutabaga/pages/rr-reservations.css?url';
// The page's own clashing faces (Sancreek, Ewert, Smokum). The sheet is `font-display: optional`, so the faces on the
// first screen are preloaded: the title's ransom words (Sancreek), the stamp and the price (Ewert) and the luggage tag
// and index card (Smokum). Reading text, the form and the dates stay Alegreya, from the shell.
import faceSheet from '@/app/fonts/rr-reservations.css?url';
import sancreekFace from '@/app/fonts/vendor/@fontsource/sancreek/files/sancreek-latin-400-normal.woff2?url';
import ewertFace from '@/app/fonts/vendor/@fontsource/ewert/files/ewert-latin-400-normal.woff2?url';
import smokumFace from '@/app/fonts/vendor/@fontsource/smokum/files/smokum-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

const PATH = '/rebar-rutabaga/reservations';

export const Route = createFileRoute('/rebar-rutabaga/reservations')({
  head: () => ({
    meta: buildMeta({
      title: 'Reservations — Rebar & Rutabaga',
      description: 'Take a table: two seatings a night, Wednesday to Saturday, 1,450 kronor a guest. Bookings open on the first of each month for the month after next.',
      path: PATH,
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: baseCss },
      { rel: 'stylesheet', href: faceSheet },
      { rel: 'stylesheet', href: pageCss },
      preloadFont(sancreekFace),
      preloadFont(ewertFace),
      preloadFont(smokumFace),
    ],
  }),
  component: ReservationsPage,
});
