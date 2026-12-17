import type { Surface } from '../maximal.test';

export default {
  name: 'visit',
  tsx: ['components/rebar-rutabaga/VisitPage.tsx'],
  css: ['components/rebar-rutabaga/pages/rr-visit.css'],
  fonts: { route: 'app/routes/rebar-rutabaga/visit.tsx', sheet: 'rr-visit.css' },
  pictures: { dirs: ['public/rebar-rutabaga/collage/visit'], min: 60 },
} satisfies Surface;
