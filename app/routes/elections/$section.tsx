import { createFileRoute, notFound } from '@tanstack/react-router';
import { SectionPage } from '@/components/elections/site/SectionPage';
import { SECTION_HEAD, isElectionSection } from '@/lib/elections/site';
import { electionsCard } from '@/lib/elections/site-head';
import { pageColor, pageLinks } from '@/components/elections/pages/assets';
import { buildMeta, buildCanonical } from '@/lib/seo';

/**
 * /elections/<section> — the microsite's sub-pages (map, races, ballot, forecast, leagues, calendar,
 * newswire, watch, methodology), one route record for all nine: the list and its head copy are
 * checked-in data (lib/elections/site.ts), and an unknown section is the microsite's own 404.
 */
export const Route = createFileRoute('/elections/$section')({
  beforeLoad: ({ params }) => {
    if (!isElectionSection(params.section)) throw notFound();
  },
  head: ({ params, matches, match }) => {
    if (!isElectionSection(params.section)) return { meta: [{ title: 'Not found | RMH Elections' }] };
    const section = params.section;
    const lite = matches.find((m) => (m.routeId as string) === '/elections')?.loaderData as
      { year: number; cycle: { kind: string; year: number; date: string } } | undefined;
    const search = (match as { search?: { p?: string; race?: string } }).search ?? {};
    const path = `/elections/${section}`;
    const shared = section === 'forecast' && !!search.p;
    const race = section === 'races' ? search.race : undefined;
    const head = SECTION_HEAD[section];
    return {
      meta: [
        ...buildMeta({
          title: shared ? `My ${lite?.year ?? ''} election map | RMH Elections` : `${head.title} | RMH Elections`,
          description: shared
            ? 'See how I called it, then paint your own map and get graded as the races are called.'
            : head.description,
          path,
          image: electionsCard(lite?.cycle, { p: shared ? search.p : undefined, race, section }),
          imageAlt: shared ? 'A shared election map' : race ? 'An election race' : head.title,
        }),
        { name: 'theme-color', content: pageColor(section) },
      ],
      links: [buildCanonical(path), ...pageLinks(section)],
    };
  },
  component: SectionRoute,
});

function SectionRoute() {
  const { section } = Route.useParams();
  return isElectionSection(section) ? <SectionPage section={section} /> : null;
}
