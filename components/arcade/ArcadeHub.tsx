/**
 * Arcade Pass hub — the daily-challenge board.
 *
 * Renders the viewer's streak, a live countdown to the next UTC reset, and the
 * three challenge cards (game art, progress, a "Play now" link, and a Claim
 * button once completed). Claims POST to `/api/arcade/claim` and then re-pull
 * `/api/arcade/` so the board stays honest.
 *
 * Its host is `ArcadeSection` (the Arcade Pass block of Create's Games tab),
 * which mounts it with no `initialState` — the board self-fetches, and its frame renders while it does. Nothing seeds
 * it from a route loader any more, so a refresh here has no loader copy to
 * invalidate; it owns its own state end to end.
 */

import { useRefusalText } from '@/components/errors/useRefusalText';
import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Link } from '@tanstack/react-router';
import { m as motion } from 'framer-motion';
import { toast } from '@/lib/toast';
import { Check, Clock, Flame, Gamepad2, Gift, Play, Trophy, Zap } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { OptimizedImage } from '@/components/ui/OptimizedImage';
import { CoinIcon } from '@/components/ui/CoinIcon';
import { games } from '@/lib/catalog';
import { APPLE_SPRING } from '@/lib/app-motion';
import { api } from '@/lib/contract/client';
import { claimArcadeChallengeApi, getArcadeStateApi } from '@/lib/arcade/arcade.contract';
import type { ArcadeState, ArcadeChallengeView } from '@/lib/quests/arcade';
import { useArrival } from '@/components/ui/arrive';

/** Milliseconds until the next UTC midnight (when challenges rotate). */
function msToUtcReset(): number {
  const now = new Date();
  const next = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate() + 1, 0, 0, 0);
  return next - now.getTime();
}

function formatCountdown(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${pad(h)}:${pad(m)}:${pad(s)}`;
}

export function ArcadeHub({
  initialState,
  hideHeader = false,
  enabled = true,
}: {
  initialState: ArcadeState | null;
  /** Hide the built-in header (the host section already names the surface). */
  hideHeader?: boolean;
  /** Fetch the board. The host passes false while the session resolves: the board's frame renders meanwhile. */
  enabled?: boolean;
}) {
  const { t } = useTranslation('site');
  const refusalText = useRefusalText();
  const [state, setState] = useState<ArcadeState | null>(initialState);
  const [claiming, setClaiming] = useState<string | null>(null);
  const [countdown, setCountdown] = useState<string | null>(null);

  // Live UTC-reset countdown. Set client-side only (avoids a hydration mismatch
  // on the ticking text).
  useEffect(() => {
    const tick = () => setCountdown(formatCountdown(msToUtcReset()));
    tick();
    const id = setInterval(tick, 1000);
    return () => clearInterval(id);
  }, []);

  const refresh = useCallback(async () => {
    try {
      setState(await api(getArcadeStateApi));
    } catch {
      /* best-effort refresh */
    }
  }, []);

  // The host mounts us empty, so this first pull is the normal path (not the
  // exception it was when a route loader seeded the board).
  useEffect(() => {
    if (enabled && !initialState) void refresh();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [enabled]);

  async function claim(challengeId: string) {
    setClaiming(challengeId);
    try {
      let data: { xp?: number; coins?: number };
      try {
        data = await api(claimArcadeChallengeApi, { body: { challengeId } });
      } catch (e) {
        toast.error(
          refusalText.maybe(e) ?? t('arcade-claim-failed', { defaultValue: 'Could not claim reward' }),
        );
        return;
      }
      toast.success(
        t('arcade-claimed', {
          xp: data.xp ?? 0,
          coins: data.coins ?? 0,
          count: Number(data.coins ?? 0), defaultValue_one: 'Reward claimed! +{{xp}} XP, +{{coins}} coin', defaultValue: 'Reward claimed! +{{xp}} XP, +{{coins}} coins',
        }),
      );
      await refresh();
    } catch {
      toast.error(t('arcade-claim-failed', { defaultValue: 'Could not claim reward' }));
    } finally {
      setClaiming(null);
    }
  }

  const arrival = useArrival(state !== null);

  // The header, the streak row's frame, the countdown and "How it works" need nothing from the board, so they render
  // from the first frame; the streak figures and three challenge-shaped rows wait for it. (Two spinners of different
  // heights used to stand in for all of it, one for the session and one for the board.)
  const streak = state?.streak;

  return (
    <div>
      {/* Desktop header row (on mobile the page's tab strip is the chrome). */}
      {!hideHeader && (
        <div className="flex items-center gap-2 border-b border-site-border px-5 py-4 max-md:sr-only max-md:border-b-0">
          <Gamepad2 className="h-5 w-5 text-site-accent" aria-hidden />
          <h1 className="text-2xl font-semibold tracking-[-0.022em] text-site-text">
            {t('arcade-title', { defaultValue: 'Arcade Pass' })}
          </h1>
        </div>
      )}

      {/* Embedded (hideHeader) it sits in a page's column, which already carries the gutter. */}
      <div className={hideHeader ? 'space-y-4 py-4' : 'space-y-4 px-4 py-4'}>
        {/* Streak + reset countdown */}
        <div className="flex flex-wrap items-center justify-between gap-4 py-3">
          <div className="flex items-center gap-3">
            <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded-site bg-site-accent/15 text-site-text">
              <Flame className="h-6 w-6" aria-hidden />
            </div>
            <div>
              <p className="flex items-center text-2xl font-semibold leading-none text-site-text">
                {streak ? (
                  <span className={arrival}>{streak.current}</span>
                ) : (
                  <Skeleton
                    className="h-6 w-8"
                    role="status"
                    aria-label={t('arcade-loading', { defaultValue: 'Loading your challenges…' })}
                  />
                )}
                <span className="ms-2 text-sm font-medium text-site-text-muted">
                  {t('arcade-day-streak', { defaultValue: 'day streak' })}
                </span>
              </p>
              <p className="mt-2 flex h-4 items-center gap-2 text-xs text-site-text-muted">
                <Trophy className="h-3 w-3" aria-hidden />
                {streak ? (
                  <span className={arrival}>
                    {t('arcade-best-streak', { best: streak.best, defaultValue: 'Best: {{best}}' })}
                  </span>
                ) : (
                  <Skeleton className="h-3 w-14" aria-hidden />
                )}
              </p>
            </div>
          </div>
          <div className="flex items-center gap-2 text-sm text-site-text-muted" aria-live="off">
            <Clock className="h-4 w-4 text-site-text-muted" aria-hidden />
            <span>
              {t('arcade-resets-in', { defaultValue: 'Resets in' })}{' '}
              <span className="font-mono tabular-nums text-site-text">
                {countdown ?? '--:--:--'}
              </span>
            </span>
          </div>
        </div>

        {/* Challenge cards */}
        {state ? (
          <div className={arrival}>
            {state.challenges.map((c) => (
              <ChallengeCard
                key={c.id}
                challenge={c}
                busy={claiming === c.id}
                onClaim={() => claim(c.id)}
              />
            ))}
          </div>
        ) : (
          <div aria-hidden>
            {[0, 1, 2].map((i) => (
              <div key={i} className="rule-row flex flex-col items-stretch gap-3 py-3 sm:flex-row">
                <Skeleton className="h-20 w-full shrink-0 sm:w-28" />
                <div className="flex min-w-0 flex-1 flex-col">
                  <SkeletonText variant="t-body" widths={['50%']} lineClassName="text-sm" />
                  <SkeletonText variant="t-meta" widths={['30%']} className="mt-1" lineClassName="text-xs" />
                  <div className="mt-auto pt-2">
                    <Skeleton className="h-1.5 w-full rounded-full" />
                    <SkeletonText variant="t-meta" widths={['8rem']} className="mt-2" lineClassName="text-xs" />
                  </div>
                </div>
                <div className="flex shrink-0 flex-col items-stretch justify-center sm:items-end">
                  <Skeleton className="h-9 w-full pointer-coarse:h-11 sm:w-28" />
                </div>
              </div>
            ))}
          </div>
        )}

        {/* How it works */}
        <div className="py-3">
          <h2 className="site-section-label mb-2">
            {t('arcade-how-title', { defaultValue: 'How it works' })}
          </h2>
          <p className="text-sm leading-relaxed text-site-text-muted">
            {t('arcade-how-body', {
              defaultValue:
                'Three new game challenges drop every day. Hit the target in the listed game to complete a challenge, then claim your XP and coins here. Complete at least one each day to keep your streak alive — challenges reset at midnight UTC.',
            })}
          </p>
        </div>
      </div>
    </div>
  );
}

function ChallengeCard({
  challenge,
  busy,
  onClaim,
}: {
  challenge: ArcadeChallengeView;
  busy: boolean;
  onClaim: () => void;
}) {
  const { t } = useTranslation('site');
  const game = games.find((g) => g.id === challenge.game);
  const pct = Math.min(100, Math.round((challenge.progress / challenge.target) * 100));
  const claimable = challenge.completed && !challenge.claimed;

  return (
    // This card used to be a three-plane pointer-parallax stack: each instance
    // mounted its own pointermove/deviceorientation listener and four springs,
    // and tilted on `rotateX/rotateY` inside a `preserve-3d` context — so a hub
    // showing N challenges ran N listeners, N spring loops and N 3D-composited
    // layers, all to lean a card a few degrees toward the cursor. Cursor
    // reactivity is retired site-wide (see the §5.1 note in app/globals.css);
    // what stays is the part that answers a real gesture, the press spring.
    <motion.div
      className="rule-row row-hover flex flex-col items-stretch gap-3 py-3 sm:flex-row"
      whileHover={{ scale: 1.008 }}
      whileTap={{ scale: 0.994 }}
      transition={APPLE_SPRING.press}
    >
      {/* Game art */}
      <div className="relative h-20 w-full shrink-0 overflow-hidden rounded-site-sm bg-site-bg sm:w-28">
        {game?.imagePath ? (
          <OptimizedImage
            src={game.imagePath}
            alt={game.title}
            width={112}
            height={80}
            layout="fullWidth"
            className="h-full w-full scale-110 object-cover"
          />
        ) : (
          <div className="flex h-full w-full items-center justify-center text-site-text-muted">
            <Gamepad2 className="h-6 w-6" aria-hidden />
          </div>
        )}
      </div>

      {/* Details */}
      <div className="flex min-w-0 flex-1 flex-col">
        <p className="text-sm font-semibold text-site-text">{challenge.title}</p>
        {game && <p className="mt-1 text-xs text-site-text-muted">{game.title}</p>}

        <div className="mt-auto pt-2">
          <div className="h-1.5 w-full overflow-hidden rounded-full bg-site-bg">
            <div className="h-full rounded-full bg-site-accent" style={{ width: `${pct}%` }} />
          </div>
          <div className="mt-2 flex items-center gap-2 text-xs text-site-text-muted">
            <span className="whitespace-nowrap tabular-nums">
              {challenge.progress} / {challenge.target}
            </span>
            <span aria-hidden>·</span>
            <span className="inline-flex items-center gap-2">
              <Zap className="h-3 w-3 text-site-accent" aria-hidden /> {challenge.xp}
            </span>
            {challenge.coins > 0 && (
              <span className="inline-flex items-center gap-2">
                <CoinIcon className="h-3 w-3" /> {challenge.coins}
              </span>
            )}
          </div>
        </div>
      </div>

      {/* Action */}
      <div className="flex shrink-0 flex-col items-stretch justify-center gap-2 sm:items-end">
        {challenge.claimed ? (
          <span className="inline-flex items-center gap-2 text-xs font-semibold text-site-text-muted">
            <Check className="h-3.5 w-3.5" aria-hidden />{' '}
            {t('arcade-claimed-label', { defaultValue: 'Claimed' })}
          </span>
        ) : claimable ? (
          <Button
            variant="default"
            loading={busy}
            onClick={onClaim}
            className="w-full sm:w-auto"
          >
            {!busy && <Gift className="h-3.5 w-3.5" aria-hidden />}
            {t('arcade-claim', { defaultValue: 'Claim' })}
          </Button>
        ) : game ? (
          // asChild: a <button> inside an <a> is invalid HTML and gives keyboard
          // users two focus stops for one action.
          <Button asChild variant="default" className="w-full sm:w-auto">
            <Link to={game.href}>
              <Play className="h-3.5 w-3.5" aria-hidden />
              {t('arcade-play-now', { defaultValue: 'Play now' })}
            </Link>
          </Button>
        ) : null}
      </div>
    </motion.div>
  );
}
