import type { Surface } from '../maximal.test';

export default {
  name: 'kitchen',
  tsx: ['components/rebar-rutabaga/KitchenPage.tsx'],
  css: ['components/rebar-rutabaga/pages/rr-kitchen.css'],
  fonts: { route: 'app/routes/rebar-rutabaga/kitchen.tsx', sheet: 'rr-kitchen.css' },
} satisfies Surface;
