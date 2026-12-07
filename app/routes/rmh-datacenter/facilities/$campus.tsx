import { createFileRoute, notFound } from '@tanstack/react-router';
import { CampusPage } from '@/components/rmh-datacenter/CampusPage';
import { CAMPUS_TITLES, isCampusId } from '@/lib/datacenter/campus-ids';
import pageCss from '@/components/rmh-datacenter/pages/campus.css?url';
// Anybody sets the campus code, its width axis read from the hall's proportions: self-hosted for this page alone
// (app/fonts/dc-campus.css), the Latin file preloaded because the code is on the first screen.
import pageFonts from '@/app/fonts/dc-campus.css?url';
import anybodyLatin from '@/app/fonts/vendor/@fontsource-variable/anybody/files/anybody-latin-wdth-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

// The head reads the slugs and English names from lib/datacenter/campus-ids.ts, not from campuses.ts: what a route
// touches outside its component lands in the entry bundle every page loads. The page itself is translated.
export const Route = createFileRoute('/rmh-datacenter/facilities/$campus')({
  beforeLoad: ({ params }) => {
    if (!isCampusId(params.campus)) throw notFound();
  },
  head: ({ params }) => {
    if (!isCampusId(params.campus)) return {};
    const path = `/rmh-datacenter/facilities/${params.campus}`;
    const name = CAMPUS_TITLES[params.campus];
    return {
      meta: buildMeta({
        title: `${name} — RMH Datacenter`,
        description: `The ${name} campus of RMH Datacenter: its hall, contracted power, PUE, cooling, power sourcing, carriers, committed capacity and latency to the other five campuses.`,
        path,
        image: ogCardPath('section', 'rmh-datacenter'),
      }),
      links: [
        { rel: 'stylesheet', href: pageFonts },
        preloadFont(anybodyLatin),
        { rel: 'stylesheet', href: pageCss },
        buildCanonical(path),
      ],
    };
  },
  component: Campus,
});

function Campus() {
  const { campus } = Route.useParams();
  return isCampusId(campus) ? <CampusPage key={campus} id={campus} /> : null;
}
