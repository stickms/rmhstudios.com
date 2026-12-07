import { createFileRoute, redirect } from '@tanstack/react-router';
import { OverviewPage } from '@/components/elections/site/OverviewPage';
import { legacyTarget } from '@/lib/elections/site';
import { electionsCard } from '@/lib/elections/site-head';
import { pageColor, pageLinks } from '@/components/elections/pages/assets';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/elections';
const DESC_FALLBACK =
  'Live election results, race calls, the chambers and every race, updated every 20 seconds, with your own predictions graded as the calls land.';

export const Route = createFileRoute('/elections/')({
  // The one-page hub's share links (`?p=`, `?league=`, `?race=`, `?state=`) now open their own page;
  // the old anchors (`#races`, `#race-<key>`, `#wire`…) are mapped client-side, where the hash exists.
  beforeLoad: ({ search }) => {
    const target = legacyTarget(search);
    if (target?.section) {
      throw redirect({
        to: '/elections/$section',
        params: { section: target.section },
        search: target.search,
        statusCode: 301,
      });
    }
  },
  head: ({ matches }) => {
    const lite = matches.find((m) => (m.routeId as string) === '/elections')?.loaderData as
      { title: string; headline: string | null; cycle: { kind: string; year: number; date: string } } | undefined;
    return {
      meta: [
        ...buildMeta({
          title: `${lite?.title ?? 'Elections'}: Live Results | RMH Elections`,
          description: lite?.headline ?? DESC_FALLBACK,
          path: PATH,
          image: electionsCard(lite?.cycle),
          imageAlt: 'Live election results',
        }),
        { name: 'theme-color', content: pageColor('overview') },
      ],
      links: [buildCanonical(PATH), ...pageLinks('overview')],
    };
  },
  component: OverviewPage,
});
