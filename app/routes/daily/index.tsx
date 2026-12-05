// app/routes/daily/index.tsx — the Daily hub: today's puzzles, the daily arcade
// mutator and the member-made Connections grids.
//
// `/daily-mutator` and `/connections` were separate pages that nothing linked to
// (2026-11-19 consolidation audit); they are tabs here now, mirrored into
// `?tab=` so the old URLs (rows in lib/route/legacy-redirects.ts) and
// back-navigation land on the right one. The puzzles tab is the interactive
// (non-3D) Daily Puzzles hub, unchanged; the strip sits at the top of its column.

import { createFileRoute, useNavigate } from '@tanstack/react-router';
import { useCallback, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { GameErrorBoundary } from '@/components/shared/GameErrorBoundary';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { buildMeta, buildCanonical } from '@/lib/seo';
import { Tabs, type TabItem } from '@/components/ui/tabs';
import { PuzzlePage } from '@/components/daily-puzzles/PuzzleShell';
import { DailyMutatorSection } from '@/components/arcade/DailyMutatorSection';
import { ConnectionsSection } from '@/components/party/ConnectionsPages';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { dailyMutatorQuery } from '@/lib/arcade/daily.queries';

// Static, not `lazy()`: Start already splits this route's component into its own
// chunk and loads it BEFORE hydrating. An inner `lazy()` can still be pending at
// hydration, and an update reaching the boundary then swaps the server-rendered
// page for the fallback (docs/archive/2026/fouc-audit-2026-10-06.md §13).
import { DailyPuzzlesHub } from '@/components/daily-puzzles/DailyPuzzlesHub';
import { ArrivalSuspense } from '@/components/ui/arrive';

const PATH = '/daily';
const DAILY_TABS = ['puzzles', 'mutator', 'connections'] as const;
type DailyTab = (typeof DAILY_TABS)[number];

function DailyIndex() {
  const { t } = useTranslation('c-daily-puzzles');
  const { tab = 'puzzles' } = Route.useSearch();
  const navigate = useNavigate();

  const setTab = useCallback(
    (next: string) => {
      void navigate({
        to: '/daily',
        search: next === 'puzzles' ? {} : { tab: next as DailyTab },
        replace: true,
      });
    },
    [navigate],
  );

  const tabs: TabItem[] = [
    { id: 'puzzles', label: t('daily-tab-puzzles', { defaultValue: 'Puzzles' }) },
    { id: 'mutator', label: t('daily-tab-mutator', { defaultValue: 'Mutator' }) },
    { id: 'connections', label: t('daily-tab-connections', { defaultValue: 'Connections' }) },
  ];

  const strip = (
    <Tabs
      tabs={tabs}
      value={tab}
      onChange={setTab}
      idBase="daily"
      aria-label={t('daily-sections-label', { defaultValue: 'Daily sections' })}
    />
  );

  if (tab === 'puzzles') {
    return (
      <GameErrorBoundary gameName="Daily Puzzles">
        {/* The section strip is chrome: it stays while anything in the hub suspends, over a placeholder of the hub's
            own hero and progress tiles. It used to disappear into a centred spinner. */}
        <ArrivalSuspense fallback={<DailyHubPending strip={strip} />}>
          <DailyPuzzlesHub sectionTabs={strip} panelId="daily-panel-puzzles" />
        </ArrivalSuspense>
      </GameErrorBoundary>
    );
  }

  return (
    <PuzzlePage width="lg">
      <div className="flex flex-col gap-4 sm:gap-6">
        {strip}
        <div role="tabpanel" id={`daily-panel-${tab}`} aria-labelledby={`daily-tab-${tab}`}>
          <h1 className="t-title mb-2 text-site-text">
            {tab === 'mutator'
              ? t('daily-mutator-heading', { defaultValue: 'Daily mutator' })
              : t('daily-connections-heading', { defaultValue: 'Connections grids' })}
          </h1>
          {tab === 'mutator' ? <DailyMutatorSection /> : <ConnectionsSection />}
        </div>
      </div>
    </PuzzlePage>
  );
}

export const Route = createFileRoute('/daily/')({
  validateSearch: (search: Record<string, unknown>): { tab?: DailyTab } =>
    DAILY_TABS.includes(search.tab as DailyTab) && search.tab !== 'puzzles'
      ? { tab: search.tab as DailyTab }
      : {},
  // The mutator's board is seeded here, as `/daily-mutator` did, so it paints with the page. `?tab=` is read from the
  // location rather than through `loaderDeps`: a dep made every tab click a new match, and the full-screen pending page
  // replaced the tab strip being used. A tab clicked later keeps the page; the mutator then loads its own board.
  loader: async ({ context, location }) => {
    if ((location.search as { tab?: unknown }).tab === 'mutator') {
      await prefetchRouteQuery(context.queryClient, dailyMutatorQuery());
    }
  },
  head: () => ({
    meta: buildMeta({
      title: 'Daily Puzzles | RMH Studios',
      description:
        'Seven daily brain puzzles, the daily arcade mutator and member-made Connections grids. A new set at midnight EST.',
      path: PATH,
    }),
    links: [buildCanonical(PATH)],
  }),
  component: DailyIndex,
});

/** The puzzle hub while a part of it suspends: its frame, the section strip, and its hero and tiles as wells. */
function DailyHubPending({ strip }: { strip: ReactNode }) {
  const { t } = useTranslation('c-daily-puzzles');
  return (
    <PuzzlePage width="lg">
      <div className="flex flex-col gap-4 sm:gap-6">
        {strip}
        <div role="tabpanel" id="daily-panel-puzzles" aria-labelledby="daily-tab-puzzles" aria-busy="true">
          <p role="status" className="sr-only">
            {t('daily-hub-loading', { defaultValue: 'Loading today’s puzzles…' })}
          </p>
          <div aria-hidden className="flex flex-col gap-4 sm:gap-6">
            <div className="flex flex-col items-center gap-2">
              <SkeletonText variant="t-meta" widths={['7rem']} className="text-sm" />
              <SkeletonText variant="t-title" widths={['14rem']} className="text-3xl sm:text-4xl" />
              <SkeletonText variant="t-meta" widths={['10rem']} className="text-sm" />
              <Skeleton className="h-9 w-48 rounded-full" />
            </div>
            <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
              {Array.from({ length: 4 }, (_, i) => (
                <Skeleton key={i} className="h-[4.25rem]" />
              ))}
            </div>
          </div>
        </div>
      </div>
    </PuzzlePage>
  );
}
