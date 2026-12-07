import { createFileRoute } from '@tanstack/react-router';
import { ReservationsPage } from '@/components/rebar-rutabaga/ReservationsPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rebar-rutabaga/reservations';

export const Route = createFileRoute('/rebar-rutabaga/reservations')({
  head: () => ({
    meta: buildMeta({
      title: 'Reservations — Rebar & Rutabaga',
      description: 'Take a table: two seatings a night, Wednesday to Saturday, 1,450 kronor a guest. Bookings open on the first of each month for the month after next.',
      path: PATH,
    }),
    links: [buildCanonical(PATH)],
  }),
  component: ReservationsPage,
});
