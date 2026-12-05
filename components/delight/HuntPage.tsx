import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery } from '@tanstack/react-query';
import { toast } from '@/lib/toast';
import { Compass, Trophy } from 'lucide-react';
import { useSession } from '@/components/Providers';
import { PageLayout } from '@/components/feed/PageLayout';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { Input } from '@/components/ui/input';
import { SignedOutPrompt } from '@/components/ui/signed-out-prompt';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { fetchJson } from '@/lib/http';
import { formatDuration } from '@/lib/delight/shared';
import { cn } from '@/lib/utils';

interface HuntData {
  state: {
    title: string;
    total: number;
    solved: number;
    finished: boolean;
    durationMs: number | null;
    hint: string | null;
    position: number | null;
  } | null;
  board: {
    rows: {
      durationMs: number | null;
      user: {
        id: string;
        name: string | null;
        image: string | null;
      };
    }[];
  } | null;
}

/** Z2 — /hunt: where members submit answers and see the completion-time leaderboard. */
export function HuntPage() {
  const { t } = useTranslation('f-delight');
  const { data: session } = useSession();
  const [answer, setAnswer] = useState('');
  const [busy, setBusy] = useState(false);
  const q = useQuery({
    queryKey: ['delight', 'hunt'],
    queryFn: () => fetchJson<HuntData>('/api/hunt'),
    enabled: !!session,
  });
  const arrival = useArrival(!q.isPending);

  const submit = async () => {
    setBusy(true);
    try {
      const r = await fetchJson<{
        correct: boolean;
        finished?: boolean;
      }>('/api/hunt/answer', {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
        },
        body: JSON.stringify({
          answer,
        }),
      });
      if (!r.correct)
        toast.error(
          t('hunt-wrong', {
            defaultValue: 'Not quite. Keep looking.',
          }),
        );
      else {
        toast.success(
          r.finished
            ? t('hunt-done-toast', {
                defaultValue: 'You finished the hunt!',
              })
            : t('hunt-right', {
                defaultValue: 'Correct! The next clue is waiting.',
              }),
        );
        setAnswer('');
        await q.refetch();
      }
    } catch (e) {
      toast.error(
        e instanceof Error
          ? e.message
          : t('hunt-error', {
              defaultValue: 'Could not check that',
            }),
      );
    } finally {
      setBusy(false);
    }
  };

  const s = q.data?.state;
  return (
    <PageLayout
      title={t('hunt-title', {
        defaultValue: 'The hunt',
      })}
      description={t('hunt-desc', {
        defaultValue: 'Clues are hidden on pages across the site. Find one, work out the answer, and enter it here.',
      })}
    >
      <div className="space-y-6 pt-4 pb-12">
        {!session ? (
          <SignedOutPrompt
            icon={Compass}
            title={t('hunt-signed-out', {
              defaultValue: 'Sign in to join the hunt',
            })}
            callbackURL="/hunt"
          />
        ) : q.isPending ? (
          // The running hunt's shape: its title, progress and hint lines, the answer field and button, then the board's
          // heading over three rows.
          <div aria-busy="true" className="space-y-6">
            <section aria-hidden className="space-y-3 py-5">
              <div className="flex h-7 items-center">
                <Skeleton className="h-4 w-48" />
              </div>
              <div className="flex h-5 items-center">
                <Skeleton className="h-3.5 w-36" />
              </div>
              <SkeletonText variant="t-body" widths={['80%']} />
              <div className="flex gap-2">
                <Skeleton className="h-10 flex-1" />
                <Skeleton className="h-9 w-20 pointer-coarse:h-11" />
              </div>
            </section>
            <section>
              <h2 className="site-section-label mb-3 flex items-center gap-2">
                <Trophy className="size-4" aria-hidden />
                {t('hunt-board', {
                  defaultValue: 'Fastest finishers',
                })}
              </h2>
              <ol aria-hidden>
                {[0, 1, 2].map((i) => (
                  <li key={i} className="rule-row flex items-center gap-3 py-3">
                    <span className="w-6 text-sm text-site-text-muted">{i + 1}</span>
                    <Skeleton className="size-7 shrink-0 rounded-full" />
                    <span className="min-w-0 flex-1">
                      <Skeleton className="h-3.5 w-32" />
                    </span>
                    <Skeleton className="h-3.5 w-12" />
                  </li>
                ))}
              </ol>
            </section>
          </div>
        ) : !s ? (
          <EmptyState
            className={arrival}
            icon={Compass}
            title={t('hunt-none', {
              defaultValue: 'No hunt is running right now',
            })}
            description={t('hunt-none-desc', {
              defaultValue: 'Check back later.',
            })}
          />
        ) : (
          <>
            <section className={cn('space-y-3 py-5', arrival)}>
              <h2 className="text-lg font-semibold text-site-text">{s.title}</h2>
              <p className="text-sm text-site-text-muted">
                {t('hunt-progress', {
                  count: Number(s.total),
                  defaultValue_one: '{{solved}} of {{total}} clue solved',
                  defaultValue: '{{solved}} of {{total}} clues solved',
                  solved: s.solved,
                  total: s.total,
                })}
              </p>
              {s.finished ? (
                <p className="text-site-text">
                  {t('hunt-finished', {
                    defaultValue: 'Finished in {{time}}. You earned the Site Hunter badge.',
                    time: formatDuration(s.durationMs ?? 0),
                  })}
                </p>
              ) : (
                <form
                  className="space-y-3"
                  onSubmit={(e) => {
                    e.preventDefault();
                    void submit();
                  }}
                >
                  <p className="text-site-text">
                    {s.hint ??
                      t('hunt-no-hint', {
                        defaultValue: 'Explore. The next clue is hidden somewhere on the site.',
                      })}
                  </p>
                  <div className="flex gap-2">
                    <Input
                      value={answer}
                      maxLength={120}
                      onChange={(e) => setAnswer(e.target.value)}
                      aria-label={t('hunt-answer', {
                        defaultValue: 'Your answer',
                      })}
                      placeholder={t('hunt-answer', {
                        defaultValue: 'Your answer',
                      })}
                    />
                    <Button type="submit" variant="default" loading={busy} disabled={!answer.trim()}>
                      {t('hunt-submit', {
                        defaultValue: 'Submit',
                      })}
                    </Button>
                  </div>
                </form>
              )}
            </section>

            <section aria-labelledby="hunt-board" className={arrival}>
              <h2 id="hunt-board" className="site-section-label mb-3 flex items-center gap-2">
                <Trophy className="size-4" aria-hidden />
                {t('hunt-board', {
                  defaultValue: 'Fastest finishers',
                })}
              </h2>
              {q.data?.board?.rows.length ? (
                <ol>
                  {q.data.board.rows.map((r, i) => (
                    <li key={r.user.id} className="rule-row flex items-center gap-3 py-3">
                      <span className="w-6 text-sm text-site-text-muted">{i + 1}</span>
                      <UserAvatar src={r.user.image} alt="" size={28} fallbackName={r.user.name ?? ''} />
                      <span className="min-w-0 flex-1 truncate text-sm text-site-text">{r.user.name}</span>
                      <span className="text-sm tabular-nums text-site-text-muted">
                        {formatDuration(r.durationMs ?? 0)}
                      </span>
                    </li>
                  ))}
                </ol>
              ) : (
                <p className="text-sm text-site-text-muted">
                  {t('hunt-board-empty', {
                    defaultValue: 'Nobody has finished yet.',
                  })}
                </p>
              )}
            </section>
          </>
        )}
      </div>
    </PageLayout>
  );
}
