/**
 * The weekly arrival strip: postings found per week over twelve weeks, counted from the rows the reader has loaded,
 * and a quick filter. It is a radio group: one week or all; Left and Right (Up and Down) move and select, Home and End
 * jump. Bars are 52px at most; the count sits above each bar as text and the week's Monday under it.
 */
import { useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import type { ArrivalWeek } from '@/lib/rmhladder/job-ledger';

export function ArrivalStrip({
  weeks,
  selected,
  onSelect,
}: {
  weeks: ArrivalWeek[];
  /** The selected week's start, or null for all. */
  selected: number | null;
  onSelect: (start: number | null) => void;
}) {
  const { t } = useTranslation('c-rmhladder');
  const fmt = useLocaleFormat();
  const refs = useRef<Array<HTMLButtonElement | null>>([]);
  const max = Math.max(1, ...weeks.map((w) => w.count));
  // Option 0 is "all weeks"; options 1..n are the weeks.
  const options: Array<number | null> = [null, ...weeks.map((w) => w.start)];
  const selectedIndex = Math.max(0, options.indexOf(selected));

  function move(to: number) {
    const i = (to + options.length) % options.length;
    onSelect(options[i] ?? null);
    refs.current[i]?.focus();
  }

  function onKey(e: React.KeyboardEvent, i: number) {
    const rtl = typeof document !== 'undefined' && document.documentElement.dir === 'rtl';
    if (e.key === 'ArrowRight' || e.key === 'ArrowDown') {
      e.preventDefault();
      move(i + (rtl && e.key === 'ArrowRight' ? -1 : 1));
    } else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') {
      e.preventDefault();
      move(i + (rtl && e.key === 'ArrowLeft' ? 1 : -1));
    } else if (e.key === 'Home') {
      e.preventDefault();
      move(0);
    } else if (e.key === 'End') {
      e.preventDefault();
      move(options.length - 1);
    }
  }

  const total = weeks.reduce((n, w) => n + w.count, 0);
  const day = (start: number) => fmt.date(new Date(start), { day: 'numeric', timeZone: 'UTC' });
  const monthDay = (start: number) => fmt.date(new Date(start), { month: 'short', day: 'numeric', timeZone: 'UTC' });

  return (
    <div className="lxl-arrivals">
      <p className="lxl-arrivals__head" id="lxl-arrivals-label">
        {t('jobs.arrivals', { defaultValue: 'Found per week' })}
      </p>
      <div role="radiogroup" aria-labelledby="lxl-arrivals-label" className="lxl-arrivals__plot">
        <button
          ref={(el) => {
            refs.current[0] = el;
          }}
          type="button"
          role="radio"
          aria-checked={selected === null}
          tabIndex={selectedIndex === 0 ? 0 : -1}
          className="lxl-wk lxl-wk--all"
          onClick={() => onSelect(null)}
          onKeyDown={(e) => onKey(e, 0)}
        >
          <span className="lxl-wk__n">{total}</span>
          <span className="lxl-wk__bar lxl-wk__bar--all" aria-hidden />
          <span className="lxl-wk__d">{t('jobs.allWeeks', { defaultValue: 'All' })}</span>
        </button>
        {weeks.map((w, i) => {
          const checked = selected === w.start;
          const first = i === 0 || new Date(w.start).getUTCMonth() !== new Date(weeks[i - 1]!.start).getUTCMonth();
          return (
            <button
              key={w.start}
              ref={(el) => {
                refs.current[i + 1] = el;
              }}
              type="button"
              role="radio"
              aria-checked={checked}
              aria-label={t('jobs.weekLabel', {
                defaultValue_one: 'Week of {{date}}: {{count}} posting',
                defaultValue: 'Week of {{date}}: {{count}} postings',
                date: monthDay(w.start),
                count: w.count,
              })}
              tabIndex={selectedIndex === i + 1 ? 0 : -1}
              className="lxl-wk"
              onClick={() => onSelect(checked ? null : w.start)}
              onKeyDown={(e) => onKey(e, i + 1)}
            >
              <span className="lxl-wk__n">{w.count || ''}</span>
              <span className="lxl-wk__bar" style={{ blockSize: `${Math.max(w.count ? 4 : 1, Math.round((w.count / max) * 52))}px` }} aria-hidden />
              <span className="lxl-wk__d">{first ? monthDay(w.start) : day(w.start)}</span>
            </button>
          );
        })}
      </div>
    </div>
  );
}
