import type { Surface } from '../maximal.test';

export default {
  name: 'course',
  tsx: ['components/rebar-rutabaga/CoursePage.tsx', 'components/rebar-rutabaga/Specimen.tsx'],
  css: ['components/rebar-rutabaga/pages/rr-course.css'],
  fonts: { route: 'app/routes/rebar-rutabaga/menu/$course.tsx', sheet: 'rr-course.css' },
} satisfies Surface;
