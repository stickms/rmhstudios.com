import type { Surface } from '../maximal.test';

export default {
  name: 'private',
  tsx: ['components/rebar-rutabaga/PrivateDiningPage.tsx'],
  css: ['components/rebar-rutabaga/pages/rr-private.css'],
  fonts: { route: 'app/routes/rebar-rutabaga/private-dining.tsx', sheet: 'rr-private.css' },
  pictures: { dirs: ['public/rebar-rutabaga/collage/private'], min: 60 },
} satisfies Surface;
