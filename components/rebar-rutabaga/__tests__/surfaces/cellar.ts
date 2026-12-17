import type { Surface } from '../maximal.test';

export default {
  name: 'cellar',
  tsx: ['components/rebar-rutabaga/CellarPage.tsx', 'components/rebar-rutabaga/cellar-decor.tsx'],
  css: ['components/rebar-rutabaga/pages/rr-cellar.css'],
  fonts: { route: 'app/routes/rebar-rutabaga/cellar.tsx', sheet: 'rr-cellar.css' },
  pictures: { dirs: ['public/rebar-rutabaga/collage/cellar'], min: 60 },
} satisfies Surface;
