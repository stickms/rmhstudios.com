import { useState } from 'react';
import { Link } from '@tanstack/react-router';
import { Button } from '@/components/ui/button';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { fetchJson } from '@/lib/http';
import { useTranslation } from 'react-i18next';
import { Trophy, Coins, Zap } from 'lucide-react';
import { UserAvatar } from './UserAvatar';
import { ColumnHeader } from './ColumnHeader';
import { EmptyState } from '@/components/ui/empty-state';
import { Skeleton } from '@/components/ui/skeleton';
import { Tabs, type TabItem } from '@/components/ui/tabs';
import { useArrival } from '@/components/ui/arrive';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

type Scope = 'global' | 'friends';

interface Entry {
  rank: number;
  userId: string;
  xp: number;
  level: number;
  coins: number;
  isViewer: boolean;
  user: { id: string; name: string | null; handle: string | null; image: string | null };
}

interface LeaderboardData {
  scope: Scope;
  entries: Entry[];
  /** The viewer and the players either side, when they are outside the top 100. */
  nearby?: Entry[] | null;
}

/** Rank medal color for the top three, else muted. */
function rankClass(rank: number): string {
  if (rank === 1) return 'text-site-podium-gold';
  if (rank === 2) return 'text-site-podium-silver';
  if (rank === 3) return 'text-site-podium-bronze';
  return 'text-site-text-muted';
}

/** One scope's board: the panel reads it and the scope strip warms the other one with it. */
export const leaderboardQuery = (scope: Scope) => ({
  queryKey: ['leaderboards', 'players', scope] as const,
  queryFn: () => fetchJson<LeaderboardData>(`/api/leaderboards/players?scope=${scope}`),
  staleTime: 30_000,
});

export function LeaderboardColumn({
  initialData,
  signedIn,
  hideHeader = false,
}: {
  /** The global board from the server; without it the column asks for it, behind rows of its own shape. */
  initialData?: LeaderboardData;
  signedIn: boolean;
  /** Hide the built-in ColumnHeader (e.g. when hosted under the /arcade tab bar). */
  hideHeader?: boolean;
}) { const fmt = useLocaleFormat().number; 
  const { t } = useTranslation('feed');
  const [scope, setScope] = useState<Scope>('global');
  // The global board is seeded by the route loader; the Friends scope is fetched on demand.
  const queryClient = useQueryClient();
  const board = useQuery({
    ...leaderboardQuery(scope),
    ...(scope === 'global' && initialData ? { initialData } : {}),
  });
  const entries = board.data?.entries ?? [];
  const loading = board.isPending;
  // Steel M9: each scope's board replaces the spinner.
  const arrival = useArrival(!loading);

  // §17.5 sweep: this Global/Friends scope toggle was a hand-rolled underline strip
  // with no tab semantics (invisible to the §16.2 design-lint gate) — migrated to
  // the shared §5.45 Tabs sheet. The Friends tab only exists when signed in.
  const scopeTabs: TabItem[] = [
    { id: 'global', label: t('leaderboard-global', { defaultValue: 'Global' }) },
    ...(signedIn
      ? [{ id: 'friends', label: t('leaderboard-friends', { defaultValue: 'Friends' }) }]
      : []),
  ];

  const renderRow = (e: Entry) => (
    <div
      key={e.userId}
      className={`flex items-center gap-3 border-b border-site-border py-3 ${
        e.isViewer ? 'bg-site-bg-subtle' : ''
      }`}
    >
      <span className={`w-6 text-center text-sm font-semibold ${rankClass(e.rank)}`}>
        {e.rank}
      </span>
      <UserAvatar user={e.user} />
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm font-semibold text-site-text">
          {e.user.name ||
            e.user.handle ||
            t('player-fallback', { defaultValue: 'Player' })}
        </p>
        <p className="flex items-center gap-2 text-xs text-site-text-muted">
          <span className="inline-flex items-center gap-1 font-semibold text-site-text">
            <Zap className="h-3 w-3" aria-hidden />
            {''}
            {t('leaderboard-level', { defaultValue: 'Lv {{n}}', n: e.level })}
          </span>
          <span>
            {fmt(e.xp)} {t('leaderboard-xp', { defaultValue: 'XP' })}
          </span>
        </p>
      </div>
      <span className="flex items-center gap-1 text-sm font-semibold text-site-text">
        <Coins className="h-3.5 w-3.5 text-site-podium-gold" aria-hidden /> {fmt(e.coins)}
      </span>
    </div>
  );

  return (
    <div>
      {!hideHeader && (
        <ColumnHeader icon={Trophy} title={t('leaderboard', { defaultValue: 'Leaderboard' })} />
      )}

      <div className="space-y-4 p-4">
        {/* Scope toggle — §5.45 tab sheet */}
        <Tabs
          tabs={scopeTabs}
          value={scope}
          onChange={(id) => setScope(id as Scope)}
          prefetch={(id) => void queryClient.prefetchQuery(leaderboardQuery(id as Scope))}
          size="sm"
          aria-label={t('leaderboard-scope-aria', { defaultValue: 'Leaderboard scope' })}
        />

        <p className="text-xs text-site-text-muted">
          {t('leaderboard-subtitle', {
            defaultValue: 'Ranked by lifetime XP. Earn XP by posting, playing, studying, and more.',
          })}
        </p>

        {loading ? (
          // The rows the board is drawn in (rank, 40px avatar, name and level line, coins), on their rules.
          <div role="status" aria-label={t('leaderboard-loading', { defaultValue: 'Loading the leaderboard…' })}>
            {Array.from({ length: 8 }, (_, i) => (
              <div key={i} aria-hidden className="flex items-center gap-3 border-b border-site-border py-3">
                <Skeleton className="mx-1 h-3.5 w-4" />
                <Skeleton className="size-10 shrink-0 rounded-full" />
                <div className="min-w-0 flex-1">
                  <div className="flex h-5 items-center">
                    <Skeleton className="h-3.5" style={{ inlineSize: i % 2 ? '42%' : '30%' }} />
                  </div>
                  <div className="flex h-4 items-center">
                    <Skeleton className="h-3 w-28" />
                  </div>
                </div>
                <Skeleton className="h-3.5 w-12" />
              </div>
            ))}
          </div>
        ) : entries.length === 0 ? (
          <EmptyState
            className={arrival}
            icon={Trophy}
            title={
              scope === 'friends'
                ? t('leaderboard-empty-friends', {
                    defaultValue: 'Follow some people to see how you stack up.',
                  })
                : t('leaderboard-empty', { defaultValue: 'No ranked players yet.' })
            }
            action={
              // Winnicott's holding environment / Seligman's learned helplessness:
              // an empty state always offers the next step, never just a dead end.
              scope === 'friends' ? (
                <Link to="/explore" search={{ q: '', tab: 'top' }}>
                  <Button variant="default">
                    {t('leaderboard-find-people', { defaultValue: 'Find people' })}
                  </Button>
                </Link>
              ) : undefined
            }
          />
        ) : (
          <div className={arrival}>
            {entries.map(renderRow)}
            {scope === 'global' && board.data?.nearby && board.data.nearby.length > 0 ? (
              <section
                aria-labelledby="leaderboard-near-you"
                className="pt-6"
              >
                <h3
                  id="leaderboard-near-you"
                  className="t-label pb-1"
                >
                  {t('leaderboard-near-you', { defaultValue: 'Around your rank' })}
                </h3>
                <p className="t-meta pb-2">
                  {t('leaderboard-near-you-hint', {
                    defaultValue: 'The players just above and below your rank.',
                  })}
                </p>
                {board.data.nearby.map(renderRow)}
              </section>
            ) : null}
          </div>
        )}
      </div>
    </div>
  );
}
