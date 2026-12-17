import type { Surface } from '../maximal.test';

export default {
  name: 'rooms',
  tsx: ['components/rebar-rutabaga/RoomsPage.tsx'],
  css: ['components/rebar-rutabaga/pages/rr-rooms.css'],
  pictures: { dirs: ['public/rebar-rutabaga/collage/rooms'], min: 60 },
  fonts: { route: 'app/routes/rebar-rutabaga/rooms.tsx', sheet: 'rr-rooms.css' },
} satisfies Surface;
