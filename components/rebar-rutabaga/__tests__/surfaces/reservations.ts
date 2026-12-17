import type { Surface } from '../maximal.test';

export default {
  name: 'reservations',
  tsx: ['components/rebar-rutabaga/ReservationsPage.tsx', 'components/rebar-rutabaga/BookingLedger.tsx'],
  css: ['components/rebar-rutabaga/pages/rr-reservations.css'],
  fonts: { route: 'app/routes/rebar-rutabaga/reservations.tsx', sheet: 'rr-reservations.css' },
  pictures: { dirs: ['public/rebar-rutabaga/collage/reservations'], min: 60 },
} satisfies Surface;
