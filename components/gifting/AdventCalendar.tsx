/** Advent calendar (G2): 24 doors, today's opens once for a small coin grant. */
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { Check, Gift, Lock } from 'lucide-react';
import { toast } from '@/lib/toast';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { CoinIcon } from '@/components/ui/CoinIcon';
import { apiJson, errorCode } from '@/components/wallet/api';
import { ADVENT_COINS, ADVENT_DOORS, adventDoorFor, type AdventState } from '@/lib/gifting/advent';

const KEY = ['advent'] as const;

export default function AdventCalendar() {
  const { t } = useTranslation('f-gifting');
  const qc = useQueryClient();
  const { data, isLoading } = useQuery({
    queryKey: KEY,
    queryFn: () => apiJson<AdventState>('/api/advent'),
  });
  const arrival = useArrival(!isLoading && !!data);

  const open = useMutation({
    mutationFn: () =>
      apiJson<{
        door: number;
        coins: number;
      }>('/api/advent', {
        method: 'POST',
      }),
    onSuccess: (r) => {
      toast.success(
        t('advent-opened', {
          count: Number(r.coins),
          defaultValue_one: 'Door {{door}} opened: +{{coins}} coin',
          defaultValue: 'Door {{door}} opened: +{{coins}} coins',
          door: r.door,
          coins: r.coins,
        }),
      );
      void qc.invalidateQueries({
        queryKey: KEY,
      });
    },
    onError: (err) => {
      const code = errorCode(err);
      toast.error(
        code === 'already-opened'
          ? t('advent-already', {
              defaultValue: "You've already opened today's door",
            })
          : t('advent-error', {
              defaultValue: "Couldn't open that door right now",
            }),
      );
      void qc.invalidateQueries({
        queryKey: KEY,
      });
    },
  });

  // The calendar is a fixed grid of 24 doors and today's door is the UTC date, so all of it renders before the
  // request: only which doors this member has opened (each door's mark, and the tally) waits for it.
  if (isLoading || !data) return <AdventPending />;
  const opened = new Set(data.opened);

  return (
    <div className="space-y-4">
      <AdventIntro today={data.today} coins={data.coins} />
      <ol className="grid grid-cols-4 gap-2 sm:grid-cols-6">
        {Array.from(
          {
            length: ADVENT_DOORS,
          },
          (_, i) => i + 1,
        ).map((door) => {
          const isToday = data.today === door;
          const done = opened.has(door);
          const past = data.today !== null && door < data.today;
          return (
            <li key={door}>
              <button
                type="button"
                disabled={!isToday || done || open.isPending}
                onClick={() => open.mutate()}
                aria-label={
                  done
                    ? t('advent-door-opened', {
                        defaultValue: 'Door {{door}}, opened',
                        door,
                      })
                    : isToday
                      ? t('advent-door-open', {
                          defaultValue: 'Open door {{door}}',
                          door,
                        })
                      : t('advent-door-shut', {
                          defaultValue: 'Door {{door}}, shut',
                          door,
                        })
                }
                // Each door is a squircle tile poured on pool-2; today's is the pearl droplet (the sheet in its rim) in
                // ink, and an opened door goes quiet with its check. The glyph under the number says which (never
                // colour alone).
                className={cn(
                  'flex aspect-square w-full flex-col items-center justify-center gap-2 rounded-[var(--lq-squircle,26%)] border border-transparent text-lg font-semibold transition-colors',
                  isToday && !done
                    ? 'text-site-text [background:linear-gradient(var(--lq-sheet),var(--lq-sheet))_padding-box,var(--lq-rim)_border-box]'
                    : done
                      ? 'bg-(--lq-pool) text-site-text-muted'
                      : 'bg-(--lq-pool-2) text-site-text-muted hover:bg-(--lq-pool-3)',
                  past && !done && 'opacity-60',
                )}
              >
                {door}
                <span className={cn('flex size-4 items-center justify-center', arrival)}>
                  {done ? (
                    <Check className="size-4" aria-hidden />
                  ) : isToday ? (
                    <Gift className="size-4" aria-hidden />
                  ) : (
                    <Lock className="size-3.5" aria-hidden />
                  )}
                </span>
              </button>
            </li>
          );
        })}
      </ol>
      <p className={cn('flex items-center gap-2 text-xs text-site-text-muted', arrival)}>
        <CoinIcon className="size-3.5" aria-hidden />
        {t('advent-tally', {
          defaultValue: '{{count}} of {{total}} doors opened this year',
          count: data.opened.length,
          total: ADVENT_DOORS,
        })}
      </p>
    </div>
  );
}

function AdventIntro({ today, coins }: { today: number | null; coins: number }) {
  const { t } = useTranslation('f-gifting');
  return (
    <p className="text-sm text-site-text-muted">
      {today === null
        ? t('advent-closed', {
            defaultValue: 'The calendar opens on December 1. One door a day until the 24th.',
          })
        : t('advent-intro', {
            defaultValue: "Open today's door for {{coins}} coins. One door a day, and a missed door stays shut.",
            coins,
          })}
    </p>
  );
}

/** The calendar before the member's opened doors are known: the real intro and 24 doors, each mark a skeleton. */
function AdventPending() {
  const { t } = useTranslation('f-gifting');
  const today = adventDoorFor(new Date());
  return (
    <div className="space-y-4">
      <AdventIntro today={today} coins={ADVENT_COINS} />
      <ol
        className="grid grid-cols-4 gap-2 sm:grid-cols-6"
        role="status"
        aria-label={t('advent-loading', { defaultValue: 'Loading the calendar…' })}
      >
        {Array.from({ length: ADVENT_DOORS }, (_, i) => i + 1).map((door) => (
          <li key={door} aria-hidden>
            <div
              className={cn(
                'flex aspect-square w-full flex-col items-center justify-center gap-2 rounded-[var(--lq-squircle,26%)] bg-(--lq-pool-2) text-lg font-semibold',
                door === today ? 'text-site-text' : 'text-site-text-muted',
                today !== null && door < today && 'opacity-60',
              )}
            >
              {door}
              <Skeleton className="size-4" />
            </div>
          </li>
        ))}
      </ol>
      <div className="flex items-center gap-2" aria-hidden>
        <CoinIcon className="size-3.5" />
        <SkeletonText variant="t-meta" widths={['12rem']} className="flex-1" />
      </div>
    </div>
  );
}
