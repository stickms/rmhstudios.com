import type { Surface } from '../maximal.test';

export default {
  name: 'home',
  tsx: ['components/rebar-rutabaga/HomePage.tsx', 'components/rebar-rutabaga/Panorama.tsx'],
  css: ['components/rebar-rutabaga/pages/rr-index.css'],
  fonts: { route: 'app/routes/rebar-rutabaga/index.tsx', sheet: 'rr-index.css' },
  pictures: { dirs: ['public/rebar-rutabaga/collage/index'], min: 60 },
} satisfies Surface;
