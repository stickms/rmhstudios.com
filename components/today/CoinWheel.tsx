import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { Button } from '@/components/ui/button';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { api } from '@/lib/contract/client';
import { dayKey } from '@/lib/streaks/kinds';
import { toast } from '@/lib/toast';
import { refreshToday, wheelQuery } from '@/lib/today.queries';
import { spinWheelApi, type WheelStateView } from '@/lib/wheel/wheel.contract';
import { focusLost, useTurnTime } from './use-day';
import { prizesOf, restAngle, smearRings, spokePath } from './wheel-motion';
import { printWheel } from './wheel-print';
import { createWheel, type WheelHost, type WheelSpin } from './wheel-spin';
import './today.css';

const SPOKE = 2.6;
/** Where the wheel stands before it has been spun: turned a little, so it reads as a thing at rest. */
const PARKED = -14;

/**
 * The daily coin wheel, at its real odds: a hundred spokes, one for each chance in a hundred, as long as the prize is
 * big. Flick it or press Spin. The hub shows the prize under the pointer as it slows, and the list beside it marks it.
 */
export function CoinWheel({ state, callbackURL }: { state: WheelStateView; callbackURL: string }) {
  const { t } = useTranslation('f-discovery');
  const fmt = useLocaleFormat();
  const queryClient = useQueryClient();
  const refusalText = useRefusalText();
  const day = dayKey();
  const turns = useTurnTime(day);
  const prizes = useMemo(() => prizesOf(state.segments, state.weights), [state.segments, state.weights]);
  const most = Math.max(...state.segments);

  const dial = useRef<HTMLDivElement>(null);
  const disc = useRef<HTMLDivElement>(null);
  const spokes = useRef<SVGSVGElement>(null);
  const picture = useRef<HTMLCanvasElement>(null);
  const reading = useRef<HTMLSpanElement>(null);
  const list = useRef<HTMLOListElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const spin = useRef<WheelSpin | null>(null);
  const [busy, setBusy] = useState(false);
  // The prize whose row the pointer is on: its spokes stand out.
  const [shown, setShown] = useState<number | null>(null);

  const won = state.today?.segment ?? null;
  const angle = won === null ? PARKED : restAngle(prizes[won]!, day);
  const live = useRef<Pick<WheelHost, 'canSpin' | 'take' | 'onRest' | 'onFail'>>({
    canSpin: () => false,
    take: async () => 0,
    onRest: () => {},
    onFail: () => {},
  });
  useLayoutEffect(() => {
    live.current = {
      canSpin: () => state.signedIn && state.canSpin && !busy,
      take: async () => {
        setBusy(true);
        return (await api(spinWheelApi)).segment;
      },
      onRest: (segment) => {
        setBusy(false);
        queryClient.setQueryData(wheelQuery().queryKey, (was: WheelStateView | undefined) => ({
          ...(was ?? state),
          canSpin: false,
          today: { segment, reward: prizes[segment]!.coins },
        }));
        void refreshToday(queryClient);
        focusLost(heading.current);
      },
      onFail: (error) => {
        setBusy(false);
        toast.error(
          refusalText.maybe(error) ??
            t('wheel-failed', { defaultValue: 'The spin did not reach us, so it is still yours. Try again.' }),
        );
        void queryClient.invalidateQueries({ queryKey: wheelQuery().queryKey });
      },
    };
  });

  useEffect(() => {
    // Written straight to the page: it changes many times a second while the wheel slows.
    const mark = (prize: number | null) => {
      if (reading.current) reading.current.textContent = prize === null ? '' : fmt.number(prizes[prize]!.coins);
      list.current?.querySelector('[data-under]')?.removeAttribute('data-under');
      if (prize !== null) list.current?.children[prize]?.setAttribute('data-under', '');
    };
    const made = createWheel({
      dial: dial.current!,
      disc: disc.current!,
      print: () => printWheel(picture.current!, spokes.current!, smearRings(prizes, SPOKE)),
      prizes,
      angle,
      seed: day,
      canSpin: () => live.current.canSpin(),
      take: () => live.current.take(),
      onPass: mark,
      onRest: (prize) => live.current.onRest(prize),
      onFail: (error) => live.current.onFail(error),
    });
    spin.current = made;
    return () => {
      spin.current = null;
      made.dispose();
    };
  }, [prizes, angle, day, fmt]);

  const title =
    won === null
      ? t('wheel-title', { defaultValue: 'The coin wheel' })
      : t('wheel-won', {
          defaultValue_one: 'You won {{formatted}} coin',
          defaultValue_other: 'You won {{formatted}} coins',
          count: state.today!.reward,
          formatted: fmt.number(state.today!.reward),
        });
  const line =
    won === null
      ? t('wheel-body', { defaultValue: 'One spin a day. A hundred spokes, one for each chance in a hundred.' })
      : turns
        ? t('wheel-next-at', { defaultValue: 'It turns again at {{time}}.', time: turns })
        : t('wheel-next-utc', { defaultValue: 'It turns again at midnight UTC.' });

  return (
    <section className="td-wheel" aria-labelledby="td-wheel-title" id="wheel">
      <div className="td-dial" ref={dial} data-chosen={won !== null || shown !== null || undefined} data-live={(state.signedIn && state.canSpin) || undefined}>
        <div className="td-disc" ref={disc} style={{ transform: `rotate(${angle}deg)` }}>
          <svg ref={spokes} viewBox="-180 -180 360 360" strokeWidth={SPOKE} strokeLinecap="round" aria-hidden="true">
            {prizes.map((p, i) => (
              <path
                key={p.coins}
                className="td-spokes"
                d={spokePath(p, most)}
                data-top={p.coins === most || undefined}
                data-hit={won === i || shown === i || undefined}
              />
            ))}
          </svg>
        </div>
        <canvas className="td-turning" ref={picture} aria-hidden="true" />
        <span className="td-pointer" aria-hidden="true" />
        <div className="td-hub">
          {won === null && !busy ? (
            state.signedIn ? (
              <Button variant="primary" className="td-hub__button" onClick={() => spin.current?.spin()}>
                {t('wheel-spin', { defaultValue: 'Spin' })}
              </Button>
            ) : (
              <Button variant="primary" className="td-hub__button" asChild>
                <Link to="/login" search={{ callbackURL }}>
                  {t('sign-in', { ns: 'common', defaultValue: 'Sign in' })}
                </Link>
              </Button>
            )
          ) : (
            <span className="td-hub__reading" ref={reading} aria-hidden="true">
              {won === null ? '' : fmt.number(state.today!.reward)}
            </span>
          )}
        </div>
      </div>
      <div className="td-odds">
        <div aria-live="polite">
          <h2 className="t-heading" id="td-wheel-title" ref={heading} tabIndex={-1}>
            {title}
          </h2>
          <p className="t-body text-site-text-muted">{line}</p>
        </div>
        <ol className="td-odds__list" ref={list} aria-label={t('wheel-odds', { defaultValue: 'Prizes and their odds' })}>
          {prizes.map((p, i) => (
            <li
              key={p.coins}
              data-hit={won === i || undefined}
              onPointerEnter={() => setShown(i)}
              onPointerLeave={() => setShown(null)}
            >
              <span className="td-odds__coins">{fmt.number(p.coins)}</span>
              <span className="td-odds__bar" style={{ '--share': p.chance / 28 } as React.CSSProperties} aria-hidden="true" />
              <span className="td-odds__chance">
                {t('wheel-chance', { defaultValue: '{{chance}} in {{of}}', chance: fmt.number(p.chance), of: fmt.number(100) })}
              </span>
            </li>
          ))}
        </ol>
      </div>
    </section>
  );
}
