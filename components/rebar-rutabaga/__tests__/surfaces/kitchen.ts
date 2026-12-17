import type { Surface } from '../maximal.test';

export default {
  name: 'kitchen',
  tsx: ['components/rebar-rutabaga/KitchenPage.tsx'],
  css: ['components/rebar-rutabaga/pages/rr-kitchen.css'],
  fonts: { route: 'app/routes/rebar-rutabaga/kitchen.tsx', sheet: 'rr-kitchen.css' },
  pictures: { dirs: ['public/rebar-rutabaga/collage/kitchen'], min: 60 },
} satisfies Surface;
