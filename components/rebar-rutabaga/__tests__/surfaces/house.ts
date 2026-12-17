import type { Surface } from '../maximal.test';
export default {
  name: 'house',
  tsx: ['components/rebar-rutabaga/HousePage.tsx'],
  css: ['components/rebar-rutabaga/pages/rr-house.css'],
  fonts: { route: 'app/routes/rebar-rutabaga/house.tsx', sheet: 'rr-house.css' },
  pictures: { dirs: ['public/rebar-rutabaga/collage/house'], min: 60 },
} satisfies Surface;
