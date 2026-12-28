import { memo, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Check } from 'lucide-react';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import type { StreakHistoryView } from '@/lib/streak.contract';
import { Pile } from './Pile';
import { isSunday, laySheet, nextMark, pilesOf, strokeFor, type PileOfDays } from './piles';
import { dayDate } from './sheet-face';
import { useRtl } from './use-day';

const PILE_W = 84;
/** The tallest the piles stand, in CSS pixels, and the most air between two sheets. */
const TALLEST = 300;
const AIRY = 11;

const Column = memo(function Column({
  pile,
  pitch,
  label,
  order,
  drawn,
  tip,
}: {
  pile: PileOfDays;
  pitch: number;
  label: string;
  order: number;
  /** The sheet drawn out of the pile, or -1. */
  drawn: number;
  tip: number;
}) {
  const height = pile.days.length * pitch;
  const sheet = drawn >= 0 ? laySheet(pile.days[drawn]!.day, drawn, PILE_W, pitch) : null;
  return (
    <div
      className="td-column"
      data-pile={order}
      data-current={pile.current || undefined}
      style={{ '--sheets': Math.min(40, pile.days.length), '--order': order } as React.CSSProperties}
    >
      <span className="td-column__count" style={{ bottom: height }}>
        {pile.days.length > 1 || pile.current ? label : ''}
      </span>
      <div className="td-column__sheets" style={{ height }}>
        <Pile className="td-pile" days={pile.days} width={PILE_W} height={height} pitch={pitch} />
        {sheet && (
          <svg className="td-column__drawn" viewBox={`0 ${-height} ${PILE_W} ${height}`} aria-hidden="true">
            <path
              className={isSunday(pile.days[drawn]!.day) ? 'td-pile__sunday' : 'td-pile__week'}
              d={`M${sheet.x1} ${sheet.y1}L${sheet.x2} ${sheet.y2}`}
              strokeWidth={strokeFor(pitch) + 1.6}
              strokeLinecap="round"
              transform={`translate(${tip} 0)`}
            />
          </svg>
        )}
      </div>
    </div>
  );
});

/**
 * Every check-in of the last year as piles of sheets, one pile a run, against a rule marked at 7, 30 and 100. The
 * pointer, a finger or the arrow keys draw one sheet out and read it.
 */
export function StreakPiles({ streak }: { streak: StreakHistoryView }) {
  const { t } = useTranslation('f-discovery');
  const fmt = useLocaleFormat();
  const rtl = useRtl();
  const { days, current } = streak;
  const piles = useMemo(() => pilesOf(days, current), [days, current]);
  const mark = nextMark(current);
  const top = Math.max(mark, ...piles.map((p) => p.days.length));
  const pitch = Math.min(AIRY, TALLEST / top);
  const marks = [7, 30, 100, mark].filter((m, i, all) => m <= top && all.indexOf(m) === i);
  const [at, setAt] = useState<{ pile: number; sheet: number } | null>(null);
  const strip = useRef<HTMLDivElement>(null);

  // The strip opens on the pile still growing.
  useLayoutEffect(() => {
    const el = strip.current;
    if (el) el.scrollLeft = (rtl ? -1 : 1) * el.scrollWidth;
  }, [piles.length, rtl]);

  const read = (e: React.PointerEvent) => {
    const column = (e.target as Element).closest<HTMLElement>('[data-pile]');
    if (!column) return setAt(null);
    const pile = Number(column.dataset.pile);
    const box = column.querySelector('.td-column__sheets')!.getBoundingClientRect();
    const sheet = Math.floor((box.bottom - e.clientY) / pitch);
    const last = piles[pile]!.days.length - 1;
    if (sheet > last + 3) return setAt(null);
    const next = { pile, sheet: Math.max(0, Math.min(last, sheet)) };
    setAt((was) => (was?.pile === next.pile && was.sheet === next.sheet ? was : next));
  };

  // The keyboard walks the same days in order.
  const starts = piles.map((_, i) => piles.slice(0, i).reduce((n, p) => n + p.days.length, 0));
  const total = streak.days.length;
  const now = at ? starts[at.pile]! + at.sheet : total - 1;
  const go = (n: number) => {
    const i = Math.max(0, Math.min(total - 1, n));
    const pile = starts.findLastIndex((s) => s <= i);
    setAt({ pile, sheet: i - starts[pile]! });
    strip.current?.children[0]?.children[pile]?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  };
  const key = (e: React.KeyboardEvent) => {
    const step: Record<string, number> = {
      ArrowUp: now + 1,
      ArrowDown: now - 1,
      ArrowRight: now + (rtl ? -1 : 1),
      ArrowLeft: now + (rtl ? 1 : -1),
      PageUp: now + 7,
      PageDown: now - 7,
      Home: 0,
      End: total - 1,
    };
    if (!(e.key in step)) return;
    e.preventDefault();
    go(step[e.key]!);
  };

  const read1 = at ? piles[at.pile]!.days[at.sheet]! : null;
  const words = (d: { day: string; coins: number }, sheet: number, of: number) =>
    t('streak-sheet', {
      defaultValue_one: '{{date}}. Day {{n}} of {{of}}, {{formatted}} coin.',
      defaultValue_other: '{{date}}. Day {{n}} of {{of}}, {{formatted}} coins.',
      date: fmt.date(dayDate(d.day), { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' }),
      n: fmt.number(sheet + 1),
      of: fmt.number(of),
      count: d.coins,
      formatted: fmt.number(d.coins),
    });
  const line =
    read1 && at
      ? words(read1, at.sheet, piles[at.pile]!.days.length)
      : t('streak-to-mark', {
          defaultValue_one: '{{formatted}} more sheet reaches {{mark}}.',
          defaultValue_other: '{{formatted}} more sheets reach {{mark}}.',
          count: mark - streak.current,
          formatted: fmt.number(mark - streak.current),
          mark: fmt.number(mark),
        });
  const last = streak.days.at(-1);
  const lastPile = piles.at(-1);

  const floor = { '--floor': `${Math.ceil(top * pitch)}px` } as React.CSSProperties;
  const scene = (
    <>
      <ol className="td-marks" aria-hidden="true">
        {marks.map((m) => (
          <li key={m} style={{ bottom: m * pitch }} data-reached={streak.longest >= m || undefined}>
            <span>
              {fmt.number(m)}
              {streak.longest >= m && <Check aria-hidden />}
            </span>
          </li>
        ))}
      </ol>
      <div className="td-strip" ref={strip}>
        <div className="td-strip__row">
          {piles.map((pile, i) => (
            <Column
              key={pile.days[0]!.day}
              pile={pile}
              pitch={pitch}
              label={fmt.number(pile.current ? streak.current : pile.days.length)}
              order={i}
              drawn={at?.pile === i ? at.sheet : -1}
              tip={rtl ? -9 : 9}
            />
          ))}
        </div>
      </div>
    </>
  );

  return (
    <div className="td-piles">
      <p className="td-piles__line t-body text-site-text-muted">{line}</p>
      {last && lastPile ? (
        <div
          className="td-piles__scene"
          style={floor}
          role="slider"
          tabIndex={0}
          aria-label={t('streak-piles', { defaultValue: 'Days checked in' })}
          aria-valuemin={1}
          aria-valuemax={total}
          aria-valuenow={now + 1}
          aria-valuetext={at ? line : words(last, lastPile.days.length - 1, lastPile.days.length)}
          onKeyDown={key}
          onBlur={() => setAt(null)}
          onPointerMove={read}
          onPointerDown={read}
          onPointerLeave={() => setAt(null)}
        >
          {scene}
        </div>
      ) : (
        <div className="td-piles__scene" style={floor}>
          {scene}
        </div>
      )}
    </div>
  );
}
