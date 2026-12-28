import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { Button } from '@/components/ui/button';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { motionStill } from '@/lib/appearance/prefs';
import type { StreakHistoryView, StreakStateView } from '@/lib/streak.contract';
import { checkInReward } from '@/lib/streaks/reward';
import { toast } from '@/lib/toast';
import { Numeral } from './Numeral';
import { Pile } from './Pile';
import { laySheet, pitchFor } from './piles';
import { Sheet } from './Sheet';
import { dayDate, sheetFace } from './sheet-face';
import { createTear, type Landing, type Tear } from './tear';
import { useCheckIn } from './use-check-in';
import { focusLost, useRtl, useTurnTime } from './use-day';
import './today.css';

/** The pile's box, in its own units; the stylesheet scales it to the column. */
const PILE = { w: 220, h: 156 };
/** The hint plays once a visit, after the page has settled. */
const HINT_MS = 1100;

/** How the count answers a sheet landing under it. */
const HOP: Keyframe[] = [
  { transform: 'translateY(0)' },
  { transform: 'translateY(5px)', offset: 0.16, easing: 'cubic-bezier(0.2, 0, 0, 1)' },
  { transform: 'translateY(-9px)', offset: 0.46, easing: 'cubic-bezier(0.5, 0, 0.9, 0.5)' },
  { transform: 'translateY(0)' },
];

/**
 * The check-in: a tear-off calendar. Today's sheet is on the pad; tearing it off checks in, and the sheet goes onto the
 * pile of days kept in a row beside it. Under it is tomorrow, not printed yet. The drawing is hidden from a screen
 * reader, which has the sentence and the button.
 *
 * Signed out, `streak` is null: the sheet still comes off, and the sentence says what it takes to keep it.
 */
export function DayPad({ day, streak }: { day: string; streak: StreakHistoryView | null }) {
  const { t } = useTranslation('f-discovery');
  const fmt = useLocaleFormat();
  const rtl = useRtl();
  const turns = useTurnTime(day);
  const { book, show } = useCheckIn(day, streak);
  const refusalText = useRefusalText();

  const pad = useRef<HTMLDivElement>(null);
  const corner = useRef<HTMLSpanElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const pile = useRef<HTMLDivElement>(null);
  const count = useRef<HTMLParagraphElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const tear = useRef<Tear | null>(null);
  const [tearing, setTearing] = useState(false);
  // A visitor's sheet: off the pad, kept nowhere.
  const [loose, setLoose] = useState<string | null>(null);
  // Bumped to put a refused sheet back on the pad.
  const [attempt, setAttempt] = useState(0);

  const kept = streak ? streak.checkedInToday : loose === day;
  const days = useMemo(() => {
    if (!streak) return loose === day ? [{ day, coins: 0 }] : [];
    return streak.current > 0 ? streak.days.slice(-streak.current) : [];
  }, [streak, loose, day]);
  // Check-ins older than the history have no sheet; the count is still the server's.
  const inARow = streak ? streak.current : days.length;
  const pitch = pitchFor(days.length, PILE.h);

  const { today, next } = useMemo(
    () => ({
      today: sheetFace(dayDate(day), fmt.date, fmt.number),
      next: sheetFace(dayDate(day, 1), fmt.date, fmt.number),
    }),
    [day, fmt],
  );
  const date = fmt.date(dayDate(day), { day: 'numeric', month: 'long', timeZone: 'UTC' });

  // What the tear reads and calls, always this render's.
  const live = useRef({ landing: (): Landing => ({ x: 0, y: 0, width: 1, turn: 0 }), onTear: () => {}, onLand: () => {} });
  // The server's answer, a refusal included: asked for as the sheet leaves, read when it lands.
  const booking = useRef<Promise<{ after: StreakStateView } | { error: unknown }> | null>(null);
  useLayoutEffect(() => {
    live.current = {
      landing: () => {
        const box = canvas.current!.getBoundingClientRect();
        const floor = pile.current!.getBoundingClientRect();
        const unit = floor.width / PILE.w;
        const sheet = laySheet(day, days.length, PILE.w, pitchFor(days.length + 1, PILE.h));
        return {
          x: floor.left - box.left + ((sheet.x1 + sheet.x2) / 2) * unit,
          // Up from the floor's own hairline, and the pile's one unit of room for the lowest sheet's stroke.
          y: floor.bottom - 1 - box.top + ((sheet.y1 + sheet.y2) / 2 - 1) * unit,
          width: (sheet.x2 - sheet.x1) * unit,
          turn: Math.atan2(sheet.y2 - sheet.y1, sheet.x2 - sheet.x1),
        };
      },
      onTear: () => {
        setTearing(true);
        if (streak) {
          booking.current = book().then(
            (after) => ({ after }),
            (error: unknown) => ({ error }),
          );
        }
      },
      onLand: () => {
        if (!streak) {
          setLoose(day);
          setTearing(false);
          return;
        }
        void booking.current?.then((answer) => {
          setTearing(false);
          if ('after' in answer) {
            show(answer.after);
            focusLost(heading.current);
            return;
          }
          toast.error(
            refusalText.maybe(answer.error) ??
              t('pad-failed', { defaultValue: 'That did not reach us, so the sheet is back on the pad. Try again.' }),
          );
          setAttempt((n) => n + 1);
        });
      },
    };
  });

  useEffect(() => {
    if (kept) return;
    const made = createTear({
      canvas: canvas.current!,
      pad: pad.current!,
      corner: corner.current!,
      rtl,
      face: today,
      landing: () => live.current.landing(),
      onTear: () => live.current.onTear(),
      onLand: () => live.current.onLand(),
    });
    tear.current = made;
    const hint = window.setTimeout(made.hint, HINT_MS);
    return () => {
      window.clearTimeout(hint);
      tear.current = null;
      made.dispose();
    };
  }, [kept, rtl, today, attempt]);

  // The count hops when a sheet lands under it.
  const before = useRef(inARow);
  useLayoutEffect(() => {
    if (inARow > before.current && !motionStill()) count.current?.animate(HOP, { duration: 460 });
    before.current = inARow;
  }, [inARow]);

  const title = kept
    ? streak
      ? t('pad-kept', { defaultValue: '{{date}} is on the pile', date })
      : t('pad-loose', { defaultValue: 'Sign in to keep {{date}}', date })
    : t('pad-open', { defaultValue: 'Tear off today to check in' });
  const paid = days.at(-1)?.coins ?? 0;
  const line = kept
    ? streak
      ? [
          paid > 0 &&
            t('pad-paid', {
              defaultValue_one: 'It paid {{formatted}} coin.',
              defaultValue_other: 'It paid {{formatted}} coins.',
              count: paid,
              formatted: fmt.number(paid),
            }),
          turns
            ? t('pad-next-at', { defaultValue: 'The next sheet opens at {{time}}.', time: turns })
            : t('pad-next-utc', { defaultValue: 'The next sheet opens at midnight UTC.' }),
        ]
          .filter(Boolean)
          .join(' ')
      : t('pad-loose-body', { defaultValue: 'Each day you keep in a row adds a sheet, and the coins grow with the pile.' })
    : t('pad-pays', {
        defaultValue_one: 'Day {{day}} pays {{formatted}} coin.',
        defaultValue_other: 'Day {{day}} pays {{formatted}} coins.',
        day: fmt.number(inARow + 1),
        count: streak?.nextReward ?? checkInReward(1),
        formatted: fmt.number(streak?.nextReward ?? checkInReward(1)),
      });

  return (
    <section className="td-desk" aria-labelledby="td-pad-title">
      <div className="td-stage">
        <div className="td-pad" ref={pad} data-open={!kept || undefined}>
          <span className="td-pad__rest" aria-hidden="true" />
          <Sheet className="td-sheet--next" face={next} rtl={rtl} unprinted />
          {!kept && <Sheet className="td-sheet--today" face={today} rtl={rtl} />}
          <span className="td-pad__corner" ref={corner} hidden={kept} aria-hidden="true" />
        </div>
        <span className="td-pad__binding" aria-hidden="true" />
        <div className="td-tally">
          <p className="td-count" ref={count}>
            <Numeral className="td-count__number" text={fmt.number(inARow)} />
            <span className="td-count__unit">
              {t('pad-in-a-row', {
                defaultValue_one: 'day in a row',
                defaultValue_other: 'days in a row',
                count: inARow,
              })}
            </span>
          </p>
          <div className="td-tally__pile" ref={pile}>
            <Pile days={days} width={PILE.w} height={Math.max(1, days.length * pitch)} pitch={pitch} />
          </div>
        </div>
        <canvas className="td-stage__paper" ref={canvas} aria-hidden="true" />
      </div>
      <div className="td-say">
        <div className="td-say__words" aria-live="polite">
          <h2 className="t-heading" id="td-pad-title" ref={heading} tabIndex={-1}>
            {title}
          </h2>
          <p className="t-body text-site-text-muted">{line}</p>
        </div>
        {!kept && (
          <Button variant="primary" disabled={tearing} onClick={() => tear.current?.tear()}>
            {t('pad-check-in', { defaultValue: 'Check in' })}
          </Button>
        )}
        {kept && !streak && (
          <Button variant="primary" asChild>
            <Link to="/login" search={{ callbackURL: '/progress?tab=today' }}>
              {t('sign-in', { ns: 'common', defaultValue: 'Sign in' })}
            </Link>
          </Button>
        )}
      </div>
    </section>
  );
}
