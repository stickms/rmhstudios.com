import { createFileRoute, notFound } from '@tanstack/react-router';
import { CoursePage } from '@/components/rebar-rutabaga/CoursePage';
import { isCourseId } from '@/lib/rebar-rutabaga/course-ids';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';
import baseCss from '@/components/rebar-rutabaga/pages/rr-base.css?url';
import pageCss from '@/components/rebar-rutabaga/pages/rr-course.css?url';
// The page's own clashing faces (Rampart One, Syne Mono, Climate Crisis), linked by this route only. The name on the
// first screen is set in Climate Crisis, so its file is preloaded.
import faceCss from '@/app/fonts/rr-course.css?url';
import titleFace from '@/app/fonts/vendor/@fontsource-variable/climate-crisis/files/climate-crisis-latin-year-normal.woff2?url';
// The faces are font-display: optional, so a face that is not preloaded usually misses the first visit: all three are
// the page's look (the name, the headings, the labels), 106 KB together.
import headFace from '@/app/fonts/vendor/@fontsource/rampart-one/files/rampart-one-latin-400-normal.woff2?url';
import monoFace from '@/app/fonts/vendor/@fontsource/syne-mono/files/syne-mono-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// The head reads English names from here, not from components/rebar-rutabaga/copy.ts:
// what a route touches outside its component lands in the entry bundle every page
// loads. The page itself is translated.
const NAMES = {
  'birch-caviar': 'Birch Sap Caviar',
  'rye-espuma': 'Rye Air, Cultured Butter Gel',
  'oyster-reverse': 'Oyster, Reverse-Spherified',
  'rutabaga-400': 'Rutabaga Sphere, 400 Days',
  'cod-nitro': 'Cod Collar, Koji, Nitro',
  'marrow-pearls': 'Bone Marrow Pearls, Lingonberry',
  'reindeer-smoke': 'Reindeer, Juniper Smoke Sphere',
  'cloudberry-frozen': 'Cloudberry, Frozen Reverse',
  gravel: 'Gravel',
} as const;

export const Route = createFileRoute('/rebar-rutabaga/menu/$course')({
  beforeLoad: ({ params }) => {
    if (!isCourseId(params.course)) throw notFound();
  },
  head: ({ params }) => {
    if (!isCourseId(params.course)) return {};
    const path = `/rebar-rutabaga/menu/${params.course}`;
    return {
      meta: buildMeta({
        title: `${NAMES[params.course]} — Rebar & Rutabaga`,
        description: `${NAMES[params.course]}: one of nine spherified courses at Rebar & Rutabaga, a tasting room in a 1963 Göteborg rebar foundry.`,
        path,
        image: ogCardPath('section', 'rebar-rutabaga'),
      }),
      links: [buildCanonical(path), { rel: 'stylesheet', href: baseCss }, { rel: 'stylesheet', href: faceCss }, { rel: 'stylesheet', href: pageCss }, preloadFont(titleFace), preloadFont(headFace), preloadFont(monoFace)],
    };
  },
  component: Course,
});

function Course() {
  const { course } = Route.useParams();
  return isCourseId(course) ? <CoursePage key={course} id={course} /> : null;
}
