import { useLayoutEffect, useRef, useState } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { Lock } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { focusLost } from '@/components/today/use-day';
import { Button } from '@/components/ui/button';
import { CoinIcon } from '@/components/ui/CoinIcon';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { motionStill } from '@/lib/appearance/prefs';
import {
  claimBattlePassTierApi,
  unlockBattlePassApi,
  type BattlePassPayload,
} from '@/lib/battlepass/battlepass.contract';
import type { PassReward } from '@/lib/battlepass/season';
import { api } from '@/lib/contract/client';
import { battlepassQuery } from '@/lib/progress.queries';
import { toast } from '@/lib/toast';
import { alongStrip, claimable, pace, punched, type Track } from './pass';

const useSceneEffect = typeof window === 'undefined' ? () => undefined : useLayoutEffect;

/**
 * The season as a strip of tickets, one for each tier: the free half above the perforation, the premium half below it.
 * Taking a reward punches its half.
 */
export function PassStrip({ pass, now }: { pass: BattlePassPayload; now: number }) {
  const { t } = useTranslation('f-discovery');
  const fmt = useLocaleFormat();
  const refusalText = useRefusalText();
  const queryClient = useQueryClient();
  const strip = useRef<HTMLDivElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [fresh, setFresh] = useState<ReadonlySet<string>>(new Set());
  const ready = claimable(pass);
  const { days, daily } = pace(pass, now);
  const next = pass.tiers[pass.currentTier];
  const said = [
    next &&
      t('pass-next', {
        defaultValue: '{{xp}} XP to ticket {{tier}}',
        xp: fmt.number(next.xpRequired - pass.seasonXp),
        tier: fmt.number(next.tier),
      }),
    t('pass-days', {
      defaultValue_one: '{{formatted}} day left',
      defaultValue_other: '{{formatted}} days left',
      count: days,
      formatted: fmt.number(days),
    }),
    daily > 0 && t('pass-pace', { defaultValue: '{{xp}} XP a day reaches the end', xp: fmt.number(daily) }),
  ].filter(Boolean);

  const show = (tier: number, smooth: boolean) => {
    const box = strip.current;
    const ticket = box?.querySelector<HTMLElement>(`[data-tier="${tier}"]`);
    if (!box || !ticket) return;
    const from = box.getBoundingClientRect();
    const at = ticket.getBoundingClientRect();
    box.scrollBy({
      left: at.left + at.width / 2 - (from.left + from.width / 2),
      behavior: smooth && !motionStill() ? 'smooth' : 'instant',
    });
  };

  // It opens where the member is: at the first reward waiting, or at the ticket being earned.
  const open = useRef(ready[0]?.tier ?? Math.min(pass.currentTier + 1, pass.tiers.length));
  useSceneEffect(() => show(open.current, false), []);

  const take = async (tier: number, track: Track) => {
    await api(claimBattlePassTierApi, { body: { tier, track } });
    setFresh((was) => new Set(was).add(`${tier}:${track}`));
    queryClient.setQueryData(battlepassQuery().queryKey, (was: BattlePassPayload | undefined) =>
      was ? punched(was, tier, track) : was,
    );
  };

  const settle = (list: ReadonlyArray<{ tier: number; track: Track }>, id: string) => async () => {
    setBusy(id);
    try {
      for (const { tier, track } of list) {
        if (list.length > 1) show(tier, true);
        await take(tier, track);
      }
    } catch (e) {
      toast.error(refusalText.maybe(e) ?? t('pass-claim-failed', { defaultValue: 'That ticket was not punched. Try again.' }));
    } finally {
      setBusy(null);
      void queryClient.invalidateQueries({ queryKey: ['progress'] });
      focusLost(heading.current);
    }
  };

  const unlock = async () => {
    setBusy('unlock');
    try {
      await api(unlockBattlePassApi);
      await queryClient.invalidateQueries({ queryKey: ['progress'] });
      focusLost(heading.current);
    } catch (e) {
      toast.error(refusalText.maybe(e) ?? t('pass-unlock-failed', { defaultValue: 'Premium was not unlocked. Try again.' }));
    } finally {
      setBusy(null);
    }
  };

  return (
    <section className="td-block" aria-labelledby="jy-pass-title">
      <div className="jy-pass__head">
        <div>
          <h2 className="t-heading" id="jy-pass-title" ref={heading} tabIndex={-1}>
            {pass.season.name}
          </h2>
          <p className="t-body text-site-text-muted">{said.join(' · ')}</p>
        </div>
        {ready.length > 1 && (
          <Button variant="primary" loading={busy === 'all'} disabled={busy !== null} onClick={() => void settle(ready, 'all')()}>
            {t('pass-claim-all', {
              defaultValue_one: 'Claim {{formatted}}',
              defaultValue_other: 'Claim all {{formatted}}',
              count: ready.length,
              formatted: fmt.number(ready.length),
            })}
          </Button>
        )}
      </div>
      <div
        className="jy-strip"
        ref={strip}
        tabIndex={0}
        role="region"
        aria-label={t('pass-strip', { defaultValue: 'Season tickets' })}
      >
        <ol
          className="jy-strip__row"
          style={{ '--along': alongStrip(pass), '--count': pass.tiers.length } as React.CSSProperties}
        >
          {pass.tiers.map((tier) => {
            const half = (track: Track, reward: PassReward | null) => {
              const id = `${tier.tier}:${track}`;
              return (
                <Half
                  track={track}
                  reward={reward}
                  reached={tier.tier <= pass.currentTier}
                  locked={track === 'paid' && !pass.premium}
                  claimed={(track === 'free' ? pass.claimedFree : pass.claimedPaid).includes(tier.tier)}
                  fresh={fresh.has(id)}
                  busy={busy === id}
                  disabled={busy !== null}
                  onTake={settle([{ tier: tier.tier, track }], id)}
                />
              );
            };
            return (
              <li key={tier.tier} className="jy-ticket" data-tier={tier.tier} data-reached={tier.tier <= pass.currentTier || undefined}>
                <span className="jy-ticket__tier">
                  <span className="sr-only">{t('pass-ticket', { defaultValue: 'Ticket' })} </span>
                  {fmt.number(tier.tier)}
                </span>
                {half('free', tier.free)}
                {half('paid', tier.premium)}
              </li>
            );
          })}
        </ol>
      </div>
      {!pass.premium && (
        <div className="jy-pass__foot">
          <p className="t-body text-site-text-muted">
            {t('pass-premium', { defaultValue: 'Premium opens the lower half of every ticket, the ones you have passed too.' })}
          </p>
          <Button loading={busy === 'unlock'} disabled={busy !== null} onClick={() => void unlock()}>
            <CoinIcon className="size-4" />
            {t('pass-unlock', { defaultValue: 'Unlock for {{coins}}', coins: fmt.number(pass.season.premiumPrice) })}
          </Button>
        </div>
      )}
    </section>
  );
}

function Half({
  track,
  reward,
  reached,
  locked,
  claimed,
  fresh,
  busy,
  disabled,
  onTake,
}: {
  track: Track;
  reward: PassReward | null;
  reached: boolean;
  locked: boolean;
  claimed: boolean;
  /** Punched just now, so the piece still falls. */
  fresh: boolean;
  busy: boolean;
  disabled: boolean;
  onTake: () => Promise<void>;
}) {
  const { t } = useTranslation('f-discovery');
  const fmt = useLocaleFormat();
  if (!reward) return <span className="jy-half" data-empty />;
  const amount = reward.amount ?? 0;
  const words = (
    <>
      {reward.type === 'coins' ? (
        <span className="jy-half__what">
          <CoinIcon className="size-4" />
          {fmt.number(amount)}
          <span className="sr-only"> {t('pass-coins', { defaultValue: 'coins' })}</span>
        </span>
      ) : reward.type === 'xp' ? (
        <span className="jy-half__what">{t('pass-xp', { defaultValue: '{{xp}} XP', xp: fmt.number(amount) })}</span>
      ) : (
        <span className="jy-half__what jy-half__what--item">{reward.label}</span>
      )}
    </>
  );
  const premium = track === 'paid' && <span className="sr-only">{t('pass-premium-half', { defaultValue: 'Premium' })}: </span>;
  if (reached && !locked && !claimed) {
    return (
      // ui-handrolled-ok: the half of the ticket is the control, drawn as paper; Button would box it
      <button type="button" className="jy-half jy-half--ready" aria-busy={busy || undefined} disabled={disabled} onClick={() => void onTake()}>
        {premium}
        {words}
        <span className="jy-half__do">{t('pass-claim', { defaultValue: 'Claim' })}</span>
      </button>
    );
  }
  return (
    <span className="jy-half" data-claimed={claimed || undefined} data-locked={locked || undefined}>
      {premium}
      {words}
      {claimed && <span className="sr-only">{t('pass-claimed', { defaultValue: 'Claimed' })}</span>}
      {claimed && <span className="jy-half__hole" data-fresh={fresh || undefined} aria-hidden="true" />}
      {locked && !claimed && <Lock className="jy-half__lock" aria-hidden />}
      {locked && !claimed && <span className="sr-only">{t('pass-locked', { defaultValue: 'Locked' })}</span>}
    </span>
  );
}
