/**
 * The yearly reading challenge on the library page (L3), as one small block under "Continue reading": the heading and
 * its actions on one line, the count with the pace and the days left on the next, and a thin bar. The full panel, with
 * the form that sets or changes a goal, is My reading's Challenge tab (./ChallengePanel.tsx).
 *
 * Its data comes with the page: the route loader seeds the goal query (app/routes/_site/library/index.tsx), so it is in
 * the server render after the shelf and never arrives on its own. It used to wait for the browser to go idle, then a
 * lazy chunk, then its own fetch, and drew a 24px count over a 10px bar with the form's controls while it did. Only when
 * the loader could not seed it does it load here, over a placeholder of the shape this device last saw
 * (`useRememberedGoalShape`), and the goal fades in once (M9).
 */
import { useEffect } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { useSession } from '@/components/Providers';
import { Button } from '@/components/ui/button';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { daysLeftInYear, paceFor } from '@/lib/reading/goal';
import { useGoal, useGoalMutations } from '@/lib/reading/client';
import type { GoalProgress } from '@/lib/reading/schema';
import { rememberGoalShape, useRememberedGoalShape } from './ChallengeSkeleton';

const HEADING_ID = 'library-challenge-heading';

export function LibraryChallenge() {
  const { t } = useTranslation('f-reading');
  const { data: session } = useSession();
  const year = new Date().getUTCFullYear();
  const { data, isPending, isError } = useGoal(year, !!session);
  const { clear } = useGoalMutations(year);
  const arrival = useArrival(!isPending);
  const reserved = useRememberedGoalShape();
  const goal = data?.goal ?? null;
  useEffect(() => {
    if (session && data) rememberGoalShape(data.goal ? 'progress' : 'form');
  }, [session, data]);

  if (!session || isError) return null;

  const heading = t('challenge-heading', { year, defaultValue: '{{year}} reading challenge' });

  return (
    <section aria-labelledby={HEADING_ID} aria-busy={isPending || undefined} className="mb-6 w-full">
      <div className="flex min-h-7 flex-wrap items-center justify-between gap-x-4 gap-y-1">
        {/* The heading is static and lands solid; only the goal below waits. */}
        <h2 id={HEADING_ID} className="t-label">
          {heading}
        </h2>
        {isPending ? (
          <Skeleton className="h-4 w-40" aria-hidden />
        ) : (
          <div className={cn('flex flex-wrap items-center gap-x-4', arrival)}>
            {goal ? (
              <>
                <Button asChild variant="ghost" size="xs">
                  <Link to="/library" search={{ view: 'reading', tab: 'challenge' }}>
                    {t('challenge-edit', { defaultValue: 'Change goal' })}
                  </Link>
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="xs"
                 
                  disabled={clear.isPending}
                  onClick={() =>
                    clear.mutate(undefined, {
                      onError: () =>
                        toast.error(
                          t('challenge-remove-failed', {
                            defaultValue: 'Could not remove your goal. Try again.',
                          }),
                        ),
                    })
                  }
                >
                  {t('challenge-remove', { defaultValue: 'Remove goal' })}
                </Button>
              </>
            ) : (
              <Button asChild variant="ghost" size="xs">
                <Link to="/library" search={{ view: 'reading', tab: 'challenge' }}>
                  {t('challenge-set-link', { defaultValue: 'Set a goal' })}
                </Link>
              </Button>
            )}
            <Button asChild variant="ghost" size="xs">
              <Link to="/library" search={{ view: 'reading' }}>
                {t('challenge-open', { defaultValue: 'My reading' })}
              </Link>
            </Button>
          </div>
        )}
      </div>

      {isPending ? (
        reserved === 'progress' ? (
          <div aria-hidden>
            <SkeletonText variant="t-body" widths={['16rem']} className="mt-1" />
            <Skeleton className="mt-2 h-1 w-full" />
          </div>
        ) : (
          <div aria-hidden className="mt-1">
            <SkeletonText variant="t-body" widths={['100%']} className="max-w-lg" />
            <SkeletonText variant="t-body" widths={['55%']} className="sm:hidden" />
          </div>
        )
      ) : goal ? (
        <GoalLine goal={goal} year={year} className={arrival} />
      ) : (
        <p className={cn('t-body mt-1 text-site-text-muted', arrival)}>
          {t('challenge-how', {
            defaultValue: 'Books count when you finish them in the reader or move them to your Read shelf.',
          })}
        </p>
      )}
    </section>
  );
}

function GoalLine({ goal, year, className }: { goal: GoalProgress; year: number; className?: string }) {
  const { t } = useTranslation('f-reading');
  const now = new Date();
  const pct = Math.min(100, Math.round((goal.done / goal.target) * 100));
  const pace = paceFor(goal.done, goal.target, goal.year, now);
  const left = daysLeftInYear(year, now);
  const unit =
    goal.unit === 'books'
      ? t('unit-books', { defaultValue: 'books' })
      : t('unit-pages', { defaultValue: 'pages' });
  const progress = t('challenge-progress', {
    done: goal.done,
    target: goal.target,
    unit,
    defaultValue: '{{done}} of {{target}} {{unit}}',
  });
  const paceText =
    pace.status === 'done'
      ? t('pace-done-short', { defaultValue: 'Goal reached' })
      : pace.status === 'ahead'
        ? t('pace-ahead', { n: Math.abs(pace.delta), unit, defaultValue: '{{n}} {{unit}} ahead of pace' })
        : pace.status === 'behind'
          ? t('pace-behind', { n: Math.abs(pace.delta), unit, defaultValue: '{{n}} {{unit}} behind pace' })
          : t('pace-on-track', { defaultValue: 'Right on pace' });
  const daysLeft = t('days-left', {
    count: left,
    defaultValue: '{{count}} day left',
    defaultValue_other: '{{count}} days left',
  });
  return (
    <div className={className}>
      <p className="t-body mt-1">
        <span className="font-semibold text-site-text">{progress}</span>
        <span className="text-site-text-muted">
          {' · '}
          {paceText}
          {' · '}
          {daysLeft}
        </span>
      </p>
      <div
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={goal.target}
        aria-valuenow={Math.min(goal.done, goal.target)}
        aria-label={progress}
        className="mt-2 h-1 w-full overflow-hidden rounded-site-sm bg-site-surface-active"
      >
        <div
          className="h-full rounded-site-sm bg-site-accent transition-[width] duration-site [html[data-jelly-motion='still']_&]:transition-none"
          style={{ width: `${pct}%` }}
        />
      </div>
    </div>
  );
}
