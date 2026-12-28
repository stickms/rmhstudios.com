/**
 * /progress — the one page for "how am I doing": the member's progress, streak
 * and achievements, the weekly recap, the yearly Wrapped, and the site's daily
 * front page.
 *
 * It replaces five pages (2026-11-19 consolidation audit): `/achievements`
 * rendered the same column as this page with another tab open, and `/recap`,
 * `/wrapped` and `/today` were reachable from nothing but each other. Their old
 * paths are rows in `lib/route/legacy-redirects.ts` and land on the matching
 * tab here.
 *
 * The tab is mirrored into `?tab=` (as on `/store`) so a notification, the old
 * URLs and back-navigation land on the right section. Each tab keeps the
 * component it always rendered; the loader fetches only what the open tab
 * shows. Today is public; every other tab is the viewer's own and asks a
 * signed-out visitor to sign in.
 */
import { useCallback } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { createFileRoute, useNavigate } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { PageTabs } from '@/components/feed/PageTabs';
import { ProgressColumn } from '@/components/feed/ProgressColumn';
import { AchievementsColumn } from '@/components/feed/AchievementsColumn';
import { RecapColumn } from '@/components/feed/RecapColumn';
import { WrappedColumn } from '@/components/feed/WrappedColumn';
import { StreaksPanel } from '@/components/today/StreaksPanel';
import { TodayPanel } from '@/components/today/TodayPanel';
import { useSession } from '@/components/Providers';
import { Spinner } from '@/components/ui/spinner';
import { SignedOutPrompt } from '@/components/ui/signed-out-prompt';
import { useArrival } from '@/components/ui/arrive';
import type { TabItem } from '@/components/ui/tabs';
import { getRequestSession } from '@/lib/auth-session.server';
import { listAchievements } from '@/lib/achievements.server';
import { getWeeklyRecap } from '@/lib/recap.server';
import { getYearlyWrapped } from '@/lib/wrapped/wrapped.server';
import { getLatestDigest } from '@/lib/discovery/today.server';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { battlepassQuery, progressSummaryQuery } from '@/lib/progress.queries';
import { dayKey } from '@/lib/streaks/kinds';
import { streakQuery, todaySummaryQuery, wheelQuery } from '@/lib/today.queries';
import { definePage } from '@/lib/route/define-page';

const PROGRESS_TABS = ['progress', 'streaks', 'achievements', 'today', 'week', 'year'] as const;
type ProgressTab = (typeof PROGRESS_TABS)[number];

// Each signed-in section is fetched server-side so it is present at first paint
// and prefetched on intent. Signed out, they answer `null` and the tab shows the
// sign-in prompt instead.
const fetchAchievements = createServerFn({ method: 'GET' }).handler(async () => {
  const session = await getRequestSession();
  return session ? await listAchievements(session.user.id) : null;
});
const fetchRecap = createServerFn({ method: 'GET' }).handler(async () => {
  const session = await getRequestSession();
  return session ? await getWeeklyRecap(session.user.id) : null;
});
const fetchWrapped = createServerFn({ method: 'GET' }).handler(async () => {
  const session = await getRequestSession();
  return session ? await getYearlyWrapped(session.user.id) : null;
});
const fetchToday = createServerFn({ method: 'GET' }).handler(() => getLatestDigest());

/**
 * A tab's section, as a query the tab strip warms before the tab is picked, so the switch lands on data rather than the
 * column's own loading state. The panel only reads it from the cache (`enabled: false`): a cold tab is fetched by its
 * column, as it always was.
 */
const pageQuery = <T,>(tab: string, fetch: () => Promise<T>) => ({
  queryKey: ['progress-page', tab] as const,
  queryFn: fetch,
  staleTime: 60_000,
});
const achievementsPageQuery = () => pageQuery('achievements', () => fetchAchievements());
const recapPageQuery = () => pageQuery('week', () => fetchRecap());
const wrappedPageQuery = () => pageQuery('year', () => fetchWrapped());
const todayPageQuery = () => pageQuery('today', () => fetchToday());

/** What the loader fetched for the open tab; the other fields stay absent. */
export interface ProgressLoaderData {
  achievements?: Awaited<ReturnType<typeof fetchAchievements>>;
  recap?: Awaited<ReturnType<typeof fetchRecap>>;
  wrapped?: Awaited<ReturnType<typeof fetchWrapped>>;
  digest?: Awaited<ReturnType<typeof fetchToday>>;
  /** The UTC day the Today tab was rendered on, so the client hydrates the sheet the server drew. */
  day?: string;
}

export const Route = createFileRoute('/_site/progress')({
  head: definePage<ProgressLoaderData>({
    path: '/progress',
    title: 'Progress | RMH Studios',
    description:
      'Your level, streak and achievements, your week and your year on RMH Studios, and the last 24 hours on the site.',
  }),
  validateSearch: (search: Record<string, unknown>): { tab?: ProgressTab } =>
    PROGRESS_TABS.includes(search.tab as ProgressTab) ? { tab: search.tab as ProgressTab } : {},
  // `?tab=` is read from the location, not through `loaderDeps` (as on /compete and /store): a dep made every tab click a
  // new match, which showed the pending page over the strip being used. The loader seeds the tab a visit opens on; the
  // others are warmed by the strip (the `*PageQuery` reads) or fetched by their column.
  staleTime: 60_000,
  loader: async ({ context, location }): Promise<ProgressLoaderData> => {
    const requested = (location.search as { tab?: unknown }).tab;
    const open: ProgressTab = PROGRESS_TABS.includes(requested as ProgressTab) ? (requested as ProgressTab) : 'progress';
    switch (open) {
      case 'progress':
        await Promise.all([
          prefetchRouteQuery(context.queryClient, progressSummaryQuery()),
          prefetchRouteQuery(context.queryClient, battlepassQuery()),
        ]);
        return {};
      case 'achievements':
        return { achievements: await fetchAchievements() };
      case 'week':
        return { recap: await fetchRecap() };
      case 'year':
        return { wrapped: await fetchWrapped() };
      case 'streaks':
        await prefetchRouteQuery(context.queryClient, streakQuery());
        return {};
      case 'today': {
        const [digest] = await Promise.all([
          fetchToday(),
          ...[streakQuery(), wheelQuery(), todaySummaryQuery(), progressSummaryQuery()].map((q) =>
            prefetchRouteQuery(context.queryClient, q as ReturnType<typeof streakQuery>),
          ),
        ]);
        return { digest, day: dayKey() };
      }
      default:
        return {};
    }
  },
  component: ProgressPage,
});

function ProgressPage() {
  const { t } = useTranslation('site');
  const { t: tFeed } = useTranslation('feed');
  const data: ProgressLoaderData = Route.useLoaderData() ?? {};
  const { tab = 'progress' } = Route.useSearch();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const { data: session, isPending } = useSession();
  // A warmed tab's data, read from the cache only; the loader's answer wins for the tab the page opened on.
  const achievements = useQuery({ ...achievementsPageQuery(), enabled: false }).data ?? data.achievements;
  const recap = useQuery({ ...recapPageQuery(), enabled: false }).data ?? data.recap;
  const wrapped = useQuery({ ...wrappedPageQuery(), enabled: false }).data ?? data.wrapped;
  // Today has no column of its own to fetch it, so its query runs when the tab opens cold.
  const todayQuery = useQuery({ ...todayPageQuery(), enabled: tab === 'today' && !data.digest });
  const digest = data.digest ?? todayQuery.data;
  const prefetchTab = useCallback(
    (next: string) => {
      if (next === 'progress') {
        void queryClient.prefetchQuery(progressSummaryQuery());
        void queryClient.prefetchQuery(battlepassQuery());
      } else if (next === 'today') {
        void queryClient.prefetchQuery(todayPageQuery());
        void queryClient.prefetchQuery(wheelQuery());
        if (!session) return;
        void queryClient.prefetchQuery(streakQuery());
        void queryClient.prefetchQuery(todaySummaryQuery());
        void queryClient.prefetchQuery(progressSummaryQuery());
      } else if (!session) return;
      else if (next === 'streaks') void queryClient.prefetchQuery(streakQuery());
      else if (next === 'achievements') void queryClient.prefetchQuery(achievementsPageQuery());
      else if (next === 'week') void queryClient.prefetchQuery(recapPageQuery());
      else if (next === 'year') void queryClient.prefetchQuery(wrappedPageQuery());
    },
    [queryClient, session],
  );
  // The section fades in when the session resolves after the spinner (M9).
  const arrival = useArrival(!isPending);

  const setTab = useCallback(
    (next: string) => {
      void navigate({ to: '/progress', search: { tab: next as ProgressTab }, replace: true });
    },
    [navigate],
  );

  const tabs: TabItem[] = [
    { id: 'progress', label: tFeed('journey-tab-progress', { defaultValue: 'Progress' }) },
    { id: 'streaks', label: tFeed('journey-tab-streaks', { defaultValue: 'Streaks' }) },
    {
      id: 'achievements',
      label: tFeed('journey-tab-achievements', { defaultValue: 'Achievements' }),
    },
    { id: 'today', label: t('progress-tab-today', { defaultValue: 'Today' }) },
    { id: 'week', label: t('progress-tab-week', { defaultValue: 'Week' }) },
    { id: 'year', label: t('progress-tab-year', { defaultValue: 'Year' }) },
  ];

  const signInTitle: Record<Exclude<ProgressTab, 'today'>, string> = {
    progress: t('sign-in-to-track-progress', { defaultValue: 'Sign in to track your progress' }),
    streaks: t('sign-in-to-track-progress', { defaultValue: 'Sign in to track your progress' }),
    achievements: t('sign-in-to-track-achievements', {
      defaultValue: 'Sign in to track achievements',
    }),
    week: t('sign-in-to-track-progress', { defaultValue: 'Sign in to track your progress' }),
    year: t('sign-in-to-see-wrapped', { defaultValue: 'Sign in to see your Wrapped' }),
  };

  function personal() {
    if (tab === 'today') return null;
    if (isPending) {
      return (
        <div className="flex justify-center py-20">
          <Spinner />
        </div>
      );
    }
    if (!session) {
      return (
        <SignedOutPrompt
          className={arrival}
          callbackURL={`/progress?tab=${tab}`}
          title={signInTitle[tab]}
        />
      );
    }
    const userId = session.user.id;
    return (
      <div className={arrival}>
        {tab === 'progress' && <ProgressColumn hideHeader />}
        {tab === 'streaks' && <StreaksPanel />}
        {tab === 'achievements' && (
          <AchievementsColumn
            userId={userId}
            hideHeader
            own
            initialData={achievements}
          />
        )}
        {tab === 'week' && (
          <RecapColumn initialData={recap} />
        )}
        {tab === 'year' && (
          <WrappedColumn initialData={wrapped} />
        )}
      </div>
    );
  }

  return (
    <PageLayout title={tFeed('progress-heading', { defaultValue: 'Progress' })}>
      <PageTabs
        tabs={tabs}
        value={tab}
        onChange={setTab}
        prefetch={prefetchTab}
        idBase="progress"
        aria-label={tFeed('journey-sections-label', { defaultValue: 'Journey sections' })}
      />
      <div role="tabpanel" id={`progress-panel-${tab}`} aria-labelledby={`progress-tab-${tab}`}>
        {tab === 'today' ? <TodayPanel first={data.day ?? dayKey()} digest={digest} /> : personal()}
      </div>
    </PageLayout>
  );
}
