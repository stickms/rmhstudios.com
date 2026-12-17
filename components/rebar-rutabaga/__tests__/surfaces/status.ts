import type { Surface } from '../maximal.test';
export default {
  name: 'status',
  tsx: ['components/rebar-rutabaga/StatusPage.tsx'],
  css: ['components/rebar-rutabaga/pages/rr-status.css'],
  fonts: { route: 'app/routes/rebar-rutabaga.tsx', sheet: 'rr-status.css' },
  pictures: { dirs: ['public/rebar-rutabaga/collage/status'], min: 45 },
} satisfies Surface;
