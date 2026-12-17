import type { Surface } from '../maximal.test';

export default {
  name: 'course',
  tsx: ['components/rebar-rutabaga/CoursePage.tsx', 'components/rebar-rutabaga/Specimen.tsx', 'components/rebar-rutabaga/course-layers.tsx'],
  css: ['components/rebar-rutabaga/pages/rr-course.css'],
  pictures: { dirs: ['public/rebar-rutabaga/collage/course'], min: 200 },
  fonts: { route: 'app/routes/rebar-rutabaga/menu/$course.tsx', sheet: 'rr-course.css' },
} satisfies Surface;
