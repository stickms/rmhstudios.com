import { useTranslation } from 'react-i18next';
import { Coins, Users } from 'lucide-react';
import { PageLayout } from '@/components/feed/PageLayout';
import { Skeleton } from '@/components/ui/skeleton';

/** What the route's meta loader knows about a tournament (app/routes/_site/tournaments.$id.tsx), or null. */
export type TournamentMeta = {
  name: string;
  gameTitle: string | null;
  playerCount: number;
  maxPlayers: number;
  prizePoolCoins: number;
} | null;

/**
 * The page while the tournament loads: its real header (the name, the way back) and the summary row the loader already
 * knows (game, prize pool, players), so only the entry fee, the status, the actions and the bracket wait. It used to
 * be a generic "Tournament" title over one filled block, and the name, the back label and the badge all arrived late.
 */
export function TournamentLoading({ meta }: { meta: TournamentMeta }) {
  const { t } = useTranslation('c-tournaments');
  const value = (known: React.ReactNode) =>
    meta ? <div className="flex items-center gap-2 font-medium">{known}</div> : <ValuePending />;
  return (
    <PageLayout
      title={meta?.name ?? t('title-tournaments-id', { defaultValue: 'Tournament' })}
      backTo="/compete?tab=tournaments"
      backLabel={t('back', { defaultValue: 'Back to tournaments' })}
      wide
      headerRight={<Skeleton className="h-5 w-20" aria-hidden />}
    >
      <div
        className="max-w-4xl space-y-4"
        role="status"
        aria-label={t('loading-tournament', { defaultValue: 'Loading the tournament…' })}
      >
        <div className="flex flex-wrap items-center gap-x-6 gap-y-3 border-b border-site-border py-4">
          <div>
            <div className="text-xs font-medium text-site-text-muted">{t('game', { defaultValue: 'Game' })}</div>
            {value(meta?.gameTitle ?? '—')}
          </div>
          <div>
            <div className="text-xs font-medium text-site-text-muted">
              {t('prize-pool', { defaultValue: 'Prize pool' })}
            </div>
            {value(
              <>
                <Coins className="size-4 text-site-warning" aria-hidden />
                {meta?.prizePoolCoins}
              </>,
            )}
          </div>
          <div>
            <div className="text-xs font-medium text-site-text-muted">{t('players', { defaultValue: 'Players' })}</div>
            {value(
              <>
                <Users className="size-4" aria-hidden />
                {meta?.playerCount}/{meta?.maxPlayers}
              </>,
            )}
          </div>
          <div>
            <div className="text-xs font-medium text-site-text-muted">
              {t('entry-fee', { defaultValue: 'Entry fee' })}
            </div>
            <ValuePending />
          </div>
        </div>
        <div className="flex flex-wrap gap-2" aria-hidden>
          <Skeleton className="h-9 w-28" />
          <Skeleton className="h-9 w-28" />
        </div>
        {/* The bracket: rounds side by side, two matches each. */}
        <div className="flex gap-6 overflow-hidden" aria-hidden>
          {[0, 1, 2].map((round) => (
            <div key={round} className="flex w-56 shrink-0 flex-col justify-around gap-4">
              {Array.from({ length: Math.max(1, 4 >> round) }, (_, i) => (
                <div key={i} className="flex flex-col gap-2 border-b border-site-border py-2">
                  <Skeleton className="h-4 w-4/5" />
                  <Skeleton className="h-4 w-3/5" />
                </div>
              ))}
            </div>
          ))}
        </div>
      </div>
    </PageLayout>
  );
}

/** One summary value still on its way, at the value's line height. */
function ValuePending() {
  return (
    <div className="flex h-6 items-center" aria-hidden>
      <Skeleton className="h-4 w-16" />
    </div>
  );
}

/** The route's pendingComponent: the same page before the meta loader has answered. */
export function TournamentPending() {
  return <TournamentLoading meta={null} />;
}
