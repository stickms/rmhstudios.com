import type { Surface } from '../maximal.test';

export default {
  name: 'menu',
  tsx: ['components/rebar-rutabaga/MenuPage.tsx', 'components/rebar-rutabaga/Plate.tsx'],
  css: ['components/rebar-rutabaga/pages/rr-menu.css'],
  fonts: { route: 'app/routes/rebar-rutabaga/menu/index.tsx', sheet: 'rr-menu.css' },
  pictures: { dirs: ['public/rebar-rutabaga/collage/menu'], min: 60 },
} satisfies Surface;
