import { useRefusalText } from '@/components/errors/useRefusalText';
import { createFileRoute, lazyRouteComponent } from '@tanstack/react-router';
import { plural } from '@/lib/core/format';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { Coins, Users, Play, Trophy, Medal } from 'lucide-react';
import { EmptyState } from '@/components/ui/empty-state';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { PageLayout } from '@/components/feed/PageLayout';
import { Button } from '@/components/ui/button';
import { Badge } from '@/components/ui/badge';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { useSession } from '@/components/Providers';
import { BracketViewSwitch } from '@/components/tournaments/BracketViewSwitch';
import { parseBracketView, type BracketViewChoice } from '@/lib/tournaments/rounds-view';
import { DisputesPanel } from '@/components/tournaments/DisputesPanel';
import { CheckInPanel, EntrantCheckIn, useStartRefusal } from '@/components/tournaments/CheckInPanel';
import { SeedingPanel } from '@/components/tournaments/SeedingPanel';
import { TournamentLoading } from '@/components/tournaments/TournamentLoading';
import { DeadlineSettings, YourNextMatch } from '@/components/tournaments/MatchSchedule';
import { SwissStandings } from '@/components/competitive/SwissStandings';
import { PickemPanel } from '@/components/competitive/PickemPanel';
import type { SerializedTournament } from '@/lib/tournaments/tournament.server';
import { api } from '@/lib/contract/client';
import { getTournamentApi } from '@/lib/tournaments/tournaments.contract';
import { prisma } from '@/lib/prisma.server';
import { getWagerGame } from '@/lib/wager/eligible-games';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { reportTournamentMatchApi } from '@/lib/tournaments/tournaments.contract';
import { orFallback } from '@/lib/errors/settle';

/**
 * A meta-only loader.
 *
 * The page itself fetches the full tournament client-side (below), which is
 * fine for the UI but leaves nothing in the server-rendered `<head>` — so every
 * tournament shared the title "Tournament | RMH Studios" and unfurled as the
 * site default. This fetches just enough for the head, and deliberately does
 * not replace the client fetch: the bracket updates live, and a loader would
 * only serve a snapshot the component immediately overwrites.
 */
const fetchTournamentMeta = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(async ({ data: id }) => {
    // A direct select rather than `getTournament`, which pulls every entrant,
    // match and payout — none of which a `<title>` needs.
    const t = await orFallback(
      prisma.tournament.findUnique({
        where: { id },
        select: {
          name: true,
          gameId: true,
          visibility: true,
          maxPlayers: true,
          prizePoolCoins: true,
          _count: { select: { entrants: true } },
        },
      }),
      null,
      { source: 'route:tournament-meta' },
    );
    if (!t) return null;
    return {
      name: t.name,
      gameTitle: getWagerGame(t.gameId)?.title ?? null,
      visibility: t.visibility,
      playerCount: t._count.entrants,
      maxPlayers: t.maxPlayers,
      prizePoolCoins: t.prizePoolCoins,
    };
  });

export const Route = createFileRoute('/_site/tournaments/$id')({
  loader: ({ params }) => fetchTournamentMeta({ data: params.id }),
  head: ({ loaderData, params }) => {
    const path = `/tournaments/${params.id}`;
    if (!loaderData || loaderData.visibility !== 'public') {
      return {
        meta: [
          { title: loaderData ? `${loaderData.name} | RMH Studios` : 'Tournament | RMH Studios' },
          { name: 'robots', content: 'noindex, follow' },
        ],
      };
    }
    const game = loaderData.gameTitle ?? 'RMH Studios';
    return {
      meta: buildMeta({
        title: `${loaderData.name} — ${game} tournament | RMH Studios`,
        description: `A ${game} tournament on RMH Studios: ${loaderData.playerCount} of ${loaderData.maxPlayers} ${plural(loaderData.maxPlayers, 'player', 'players')}, ${loaderData.prizePoolCoins} ${plural(loaderData.prizePoolCoins, 'coin', 'coins')} in the prize pool.`,
        path,
      }),
      links: [buildCanonical(path)],
    };
  },
  validateSearch: (search: Record<string, unknown>): { view?: BracketViewChoice } => {
    const view = parseBracketView(search.view);
    return view ? { view } : {};
  },
  component: TournamentDetailPage,
  // Lazy: a pendingComponent is not split out of the route module, so a static one would ride in every page's entry.
  pendingComponent: lazyRouteComponent(() => import('@/components/tournaments/TournamentLoading'), 'TournamentPending'),
});


function TournamentDetailPage() {
  const { t } = useTranslation('c-tournaments');
  const refusalText = useRefusalText();
  const startRefusal = useStartRefusal();
  const { id } = Route.useParams();
  const meta = Route.useLoaderData();
  const { view } = Route.useSearch();
  const navigate = Route.useNavigate();
  const { data: session } = useSession();
  const viewerId = session?.user?.id ?? null;
  const isAdmin = (session?.user as { isAdmin?: boolean } | undefined)?.isAdmin ?? false;

  const [tourney, setTourney] = useState<SerializedTournament | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [reportingId, setReportingId] = useState<string | null>(null);
  const arrival = useArrival(!loading);

  const load = useCallback(async () => {
    try {
      const data = await api(getTournamentApi, { params: { id }, retries: 0 });
      setTourney(data.tournament ?? null);
    } catch {
      setTourney(null);
    }
    setLoading(false);
  }, [id]);

  useEffect(() => {
    void load();
  }, [load]);

  const act = async (path: string, okMsg: string) => {
    setBusy(true);
    try {
      const res = await fetch(path, { method: 'POST' });
      const data = await res.json().catch(() => ({}));
      if (!res.ok) {
        toast.error(
          startRefusal(data.code, data.details) ??
            data.error ??
            t('failed', { defaultValue: 'Something went wrong' }),
        );
        return;
      }
      toast.success(okMsg);
      await load();
    } finally {
      setBusy(false);
    }
  };

  const report = async (matchId: string, winnerEntrantId: string) => {
    setReportingId(matchId);
    try {
      const data = await api(reportTournamentMatchApi, {
        params: { id, matchId },
        body: { winnerEntrantId },
      });
      if (data.tournamentComplete)
        toast.success(t('complete', { defaultValue: 'Tournament complete — prizes paid out!' }));
      else toast.success(t('result-recorded', { defaultValue: 'Result recorded' }));
      await load();
    } catch (e) {
      toast.error(refusalText.maybe(e) ?? t('failed', { defaultValue: 'Something went wrong' }));
    } finally {
      setReportingId(null);
    }
  };

  if (loading) return <TournamentLoading meta={meta} />;
  if (!tourney) {
    return (
      <PageLayout title={t('title-tournaments-id', { defaultValue: 'Tournament' })} backTo="/compete?tab=tournaments">
        <EmptyState
          className={arrival}
          icon={Trophy}
          title={t('not-found', { defaultValue: 'This tournament no longer exists.' })}
        />
      </PageLayout>
    );
  }

  const isHost = viewerId === tourney.createdById;
  const canManage = isHost || isAdmin;
  const canReport = (isHost || isAdmin) && tourney.status === 'LIVE';
  const full = tourney.playerCount >= tourney.maxPlayers;
  const winner = tourney.entrants?.find((e) => e.placement === 1);
  // What each paid place won, by member (the payouts `getTournament` already returns).
  const prizeOf = new Map((tourney.payouts ?? []).map((p) => [p.userId, p.amountCoins]));

  return (
    <PageLayout
      title={tourney.name}
      backTo="/compete?tab=tournaments"
      backLabel={t('back', { defaultValue: 'Back to tournaments' })}
      headerRight={
        <Badge
          variant={
            tourney.status === 'LIVE'
              ? 'default'
              : tourney.status === 'COMPLETE'
                ? 'success'
                : 'default'
          }
        >
          {tourney.status === 'REGISTRATION'
            ? t('registering', { defaultValue: 'Registering' })
            : tourney.status === 'LIVE'
              ? t('live', { defaultValue: 'Live' })
              : tourney.status === 'CANCELLED'
                ? t('status-cancelled', { defaultValue: 'Cancelled' })
                : t('done-tournaments-id', { defaultValue: 'Finished' })}
        </Badge>
      }
    >
      <div className={cn('space-y-4', arrival)}>
        {/* Summary */}
        <div className="flex flex-wrap items-center gap-x-6 gap-y-3 border-b border-site-border py-4">
          <div>
            <div className="text-xs font-medium text-site-text-muted">
              {t('game', { defaultValue: 'Game' })}
            </div>
            <div className="font-medium">{tourney.gameTitle ?? tourney.gameId}</div>
          </div>
          <div>
            <div className="text-xs font-medium text-site-text-muted">
              {t('prize-pool', { defaultValue: 'Prize pool' })}
            </div>
            <div className="flex items-center gap-2 font-medium">
              <Coins className="size-4 text-site-warning" aria-hidden />
              {tourney.prizePoolCoins || tourney.seedPoolCoins}
            </div>
          </div>
          <div>
            <div className="text-xs font-medium text-site-text-muted">
              {t('players', { defaultValue: 'Players' })}
            </div>
            <div className="flex items-center gap-2 font-medium">
              <Users className="size-4" aria-hidden />
              {tourney.playerCount}/{tourney.maxPlayers}
            </div>
          </div>
          <div>
            <div className="text-xs font-medium text-site-text-muted">
              {t('entry-fee', { defaultValue: 'Entry fee' })}
            </div>
            <div className="font-medium">
              {tourney.entryFeeCoins > 0
                ? t('n-coins', { count: Number(tourney.entryFeeCoins), defaultValue_one: '{{n}} coin', defaultValue: '{{n}} coins', n: tourney.entryFeeCoins })
                : t('free', { defaultValue: 'Free' })}
            </div>
          </div>
        </div>

        {/* Winner banner */}
        {tourney.status === 'COMPLETE' && winner && (
          <div className="flex items-center gap-3 border-b border-site-border py-4">
            <Trophy className="size-8 shrink-0 text-site-warning" aria-hidden />
            <div>
              <div className="text-xs font-medium text-site-text-muted">
                {t('champion', { defaultValue: 'Champion' })}
              </div>
              <div className="text-lg font-semibold">{winner.user?.name}</div>
            </div>
          </div>
        )}

        {/* Actions */}
        <div className="flex flex-wrap gap-2">
          {tourney.status === 'REGISTRATION' && viewerId && !tourney.viewerEntered && !full && (
            <Button
              onClick={() =>
                act(
                  `/api/tournaments/${id}/register`,
                  t('registered', { defaultValue: "You're in!" }),
                )
              }
              loading={busy}
            >
              {tourney.entryFeeCoins > 0
                ? t('register-fee', {
                    defaultValue: 'Register · {{n}} 🪙',
                    n: tourney.entryFeeCoins,
                  })
                : t('register', { defaultValue: 'Register' })}
            </Button>
          )}
          {tourney.status === 'REGISTRATION' && tourney.viewerEntered && (
            <Button
              variant="default"
              onClick={() =>
                act(
                  `/api/tournaments/${id}/withdraw`,
                  t('withdrew', { defaultValue: 'Withdrew and refunded' }),
                )
              }
              loading={busy}
            >
              {t('withdraw', { defaultValue: 'Withdraw' })}
            </Button>
          )}
          {tourney.status === 'REGISTRATION' && canManage && (
            <Button
              variant="default"
              onClick={() =>
                act(
                  `/api/tournaments/${id}/start`,
                  t('started', { defaultValue: 'Bracket started!' }),
                )
              }
              loading={busy}
              disabled={tourney.playerCount < 2}
            >
              <Play className="size-4" aria-hidden />
              {t('start', { defaultValue: 'Start' })}
            </Button>
          )}
          {(tourney.status === 'REGISTRATION' || tourney.status === 'LIVE') && canManage && (
            <Button
              variant="danger"
              onClick={() =>
                act(
                  `/api/tournaments/${id}/cancel`,
                  t('cancelled', { defaultValue: 'Cancelled and refunded' }),
                )
              }
              loading={busy}
            >
              {t('cancel-tournaments-id', { defaultValue: 'Cancel & refund' })}
            </Button>
          )}
        </div>

        <CheckInPanel tourney={tourney} viewerId={viewerId} canManage={canManage} onChanged={load} />

        <SeedingPanel tourney={tourney} canManage={canManage} onChanged={load} />

        <DeadlineSettings tourney={tourney} canManage={canManage} onChanged={load} />

        {/* Bracket (live / complete, or cancelled after it started: its open matches read "Cancelled") */}
        {(tourney.status === 'LIVE' ||
          tourney.status === 'COMPLETE' ||
          (tourney.status === 'CANCELLED' && (tourney.matches?.length ?? 0) > 0)) && (
          <div>
            <h2 className="site-section-label mb-3">
              {t('bracket-tournaments-id', { defaultValue: 'Bracket' })}
            </h2>
            <YourNextMatch tourney={tourney} viewerId={viewerId} />
            {canReport && <DisputesPanel tournament={tourney} onChanged={load} />}
            <BracketViewSwitch
              tournament={tourney}
              canReport={canReport}
              reportingId={reportingId}
              onReport={report}
              viewerId={viewerId}
              onChanged={load}
              urlView={view ?? null}
              onViewChange={(next) => void navigate({ search: { view: next }, replace: true })}
            />
            {canReport && (
              <p className="mt-3 text-xs text-site-text-muted">
                {t('report-hint', {
                  defaultValue: 'Tap the winner of each match to advance the bracket.',
                })}
              </p>
            )}
          </div>
        )}

        {tourney.format === 'SWISS' && tourney.status !== 'REGISTRATION' && (
          <SwissStandings tournament={tourney} />
        )}

        {tourney.format === 'SINGLE_ELIM' && tourney.status !== 'CANCELLED' && (
          <PickemPanel tournament={tourney} signedIn={!!viewerId} />
        )}

        {tourney.status === 'CANCELLED' && (
          <p className="t-body border-b border-site-border py-4">
            {t('cancelled-refunded', {
              ns: 'tournament-prizes',
              defaultValue: 'Cancelled — entry fees were refunded',
            })}
          </p>
        )}

        {/* Entrants */}
        <div>
          <h2 className="site-section-label mb-3">
            {t('entrants', { defaultValue: 'Entrants' })} ({tourney.playerCount})
          </h2>
          {tourney.status === 'COMPLETE' && tourney.prizePoolCoins > 0 && (
            <p className="t-meta mb-3">
              {tourney.rakeBps
                ? t('pool-rake', {
                    ns: 'tournament-prizes',
                    defaultValue: 'Prize pool: {{n}} coins, rake {{pct}}%',
                    n: tourney.prizePoolCoins,
                    pct: tourney.rakeBps / 100,
                  })
                : t('pool', {
                    ns: 'tournament-prizes',
                    defaultValue: 'Prize pool: {{n}} coins',
                    n: tourney.prizePoolCoins,
                  })}
            </p>
          )}
          <div className="grid gap-3 sm:grid-cols-2">
            {(tourney.entrants ?? []).map((e) => (
              <div key={e.id} className="rule-row flex items-center gap-2 py-3">
                {e.placement ? (
                  <span className="w-5 text-center text-sm font-semibold text-site-text-muted">
                    {e.placement === 1 ? (
                      <Trophy role="img" className="inline size-4 text-site-warning" aria-label={t('champion', { defaultValue: 'Champion' })} />
                    ) : e.placement <= 3 ? (
                      <Medal className="inline size-4 text-site-text-muted" aria-hidden />
                    ) : (
                      `#${e.placement}`
                    )}
                  </span>
                ) : (
                  e.seed != null && (
                    <span className="w-5 text-center text-xs text-site-text-muted">{e.seed}</span>
                  )
                )}
                <UserAvatar
                  src={e.user?.image ?? null}
                  alt={e.user?.name ?? ''}
                  size={24}
                  fallbackName={e.user?.name ?? '?'}
                />
                <span className="truncate text-sm">{e.user?.name}</span>
                {e.placement != null && e.seed != null && (tourney.format === 'SINGLE_ELIM' || tourney.format === 'DOUBLE_ELIM') && (
                  <span className="t-meta">
                    {t('seed-label', { ns: 'tournament-seeding', defaultValue: 'Seed {{seed}}', seed: e.seed })}
                  </span>
                )}
                <EntrantCheckIn tourney={tourney} entrant={e} canManage={canManage} onChanged={load} />
                {tourney.status === 'COMPLETE' && (
                  <span className="t-meta ml-auto shrink-0">
                    {prizeOf.get(e.user?.id ?? '') != null
                      ? t('prize-won', {
                          ns: 'tournament-prizes',
                          count: prizeOf.get(e.user?.id ?? '') ?? 0,
                          n: prizeOf.get(e.user?.id ?? '') ?? 0,
                          defaultValue_one: '{{n}} coin',
                          defaultValue: '{{n}} coins',
                        })
                      : t('prize-none', { ns: 'tournament-prizes', defaultValue: '—' })}
                  </span>
                )}
                {(tourney.status === 'LIVE' || tourney.status === 'COMPLETE') && (
                  <span className={cn('text-xs text-site-text-muted', tourney.status === 'COMPLETE' ? 'shrink-0' : 'ms-auto')}>
                    {e.wins}–{e.losses}
                  </span>
                )}
              </div>
            ))}
          </div>
        </div>
      </div>
    </PageLayout>
  );
}
