/**
 * The price ruler: a 24-bar histogram of the homes in view with two draggable handles. It is the min/max price filter
 * and the distribution in one object: bars outside the range are stone, inside are teal, and a labelled tick marks the
 * median. Each handle is a `role="slider"` with `aria-valuetext`; arrow keys move it one bar (Shift: five). Dragging
 * shows the range live and commits on release, so one drag is one search.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { currentDocumentLocale, formatNumber } from '@/lib/core/format';
import { barInside, compactPrice, type Ruler } from '@/lib/homes/plat';

interface PriceRulerProps {
  ruler: Ruler;
  /** The committed range; undefined ends are the ruler's own ends. */
  min?: number;
  max?: number;
  median: number;
  rent: boolean;
  onCommit: (min: number | undefined, max: number | undefined) => void;
}

const usd = (n: number) => `$${formatNumber(Math.round(n), currentDocumentLocale())}`;

export function PriceRuler({ ruler, min, max, median, rent, onCommit }: PriceRulerProps) {
  const { t } = useTranslation('c-homes');
  const track = useRef<HTMLDivElement>(null);
  const span = ruler.max - ruler.min;
  const flat = span <= 0;
  const [lo, setLo] = useState(min ?? ruler.min);
  const [hi, setHi] = useState(max ?? ruler.max);
  const drag = useRef<'lo' | 'hi' | null>(null);
  const timer = useRef<number | undefined>(undefined);

  // The committed range (or a new domain) is the truth when no drag is in flight.
  useEffect(() => {
    if (drag.current) return;
    setLo(Math.max(ruler.min, min ?? ruler.min));
    setHi(Math.min(ruler.max, max ?? ruler.max));
  }, [min, max, ruler.min, ruler.max]);
  useEffect(() => () => window.clearTimeout(timer.current), []);

  const pct = (v: number) => (flat ? 0 : ((v - ruler.min) / span) * 100);
  const commit = (a: number, b: number) => onCommit(a <= ruler.min ? undefined : a, b >= ruler.max ? undefined : b);
  const commitSoon = (a: number, b: number) => {
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => commit(a, b), 400);
  };

  const valueAt = (clientX: number) => {
    const el = track.current;
    if (!el) return ruler.min;
    const r = el.getBoundingClientRect();
    const rtl = getComputedStyle(el).direction === 'rtl';
    const f = Math.min(1, Math.max(0, rtl ? (r.right - clientX) / r.width : (clientX - r.left) / r.width));
    return Math.round((ruler.min + f * span) / ruler.step) * ruler.step;
  };

  const onPointerDown = (which: 'lo' | 'hi') => (e: React.PointerEvent<HTMLButtonElement>) => {
    drag.current = which;
    e.currentTarget.setPointerCapture(e.pointerId);
  };
  const onPointerMove = (e: React.PointerEvent<HTMLButtonElement>) => {
    const which = drag.current;
    if (!which) return;
    const v = valueAt(e.clientX);
    if (which === 'lo') setLo(Math.min(v, hi - ruler.step));
    else setHi(Math.max(v, lo + ruler.step));
  };
  const onPointerUp = () => {
    if (!drag.current) return;
    drag.current = null;
    commit(lo, hi);
  };

  const onKey = (which: 'lo' | 'hi') => (e: React.KeyboardEvent) => {
    const rtl = getComputedStyle(e.currentTarget).direction === 'rtl';
    const unit = ruler.step * (e.shiftKey ? 5 : 1);
    const cur = which === 'lo' ? lo : hi;
    let target: number;
    if (e.key === 'ArrowRight') target = cur + (rtl ? -unit : unit);
    else if (e.key === 'ArrowLeft') target = cur + (rtl ? unit : -unit);
    else if (e.key === 'ArrowUp') target = cur + unit;
    else if (e.key === 'ArrowDown') target = cur - unit;
    else if (e.key === 'Home') target = which === 'lo' ? ruler.min : lo + ruler.step;
    else if (e.key === 'End') target = which === 'hi' ? ruler.max : hi - ruler.step;
    else return;
    e.preventDefault();
    if (which === 'lo') {
      const next = Math.max(ruler.min, Math.min(hi - ruler.step, target));
      setLo(next);
      commitSoon(next, hi);
    } else {
      const next = Math.min(ruler.max, Math.max(lo + ruler.step, target));
      setHi(next);
      commitSoon(lo, next);
    }
  };

  const peak = useMemo(() => Math.max(1, ...ruler.bars), [ruler.bars]);
  const bw = 10;
  const inside = (i: number) => barInside(ruler, i, lo, hi);
  const word = rent
    ? t('ruler-per-month', { defaultValue: 'a month' })
    : t('ruler-asking', { defaultValue: 'asking' });
  const medianLeft = pct(median);

  return (
    <div className="ix-ruler" data-flat={flat || undefined}>
      <div className="ix-ruler-head">
        <span className="ix-label">{t('ruler-title', { defaultValue: 'Price' })}</span>
        <output className="ix-ruler-out" aria-live="off">
          {flat ? '—' : `${usd(lo)} – ${hi >= ruler.max ? `${usd(hi)}+` : usd(hi)}`}
        </output>
      </div>
      <div className="ix-ruler-track" ref={track}>
        <svg viewBox={`0 0 ${ruler.bars.length * bw} 120`} preserveAspectRatio="none" aria-hidden="true" focusable="false">
          {ruler.bars.map((n, i) => {
            const h = n === 0 ? 0 : Math.max(3, (n / peak) * 112);
            return <rect key={i} x={i * bw + 1} y={118 - h} width={bw - 2} height={h} className={inside(i) ? 'is-in' : 'is-out'} />;
          })}
          <line x1="0" x2={ruler.bars.length * bw} y1="118.5" y2="118.5" className="base" />
        </svg>
        {!flat && median > 0 ? (
          <span className="ix-median" style={{ insetInlineStart: `${medianLeft}%` }} aria-hidden="true">
            <b>{t('ruler-median', { defaultValue: 'median {{price}}', price: compactPrice(median) })}</b>
          </span>
        ) : null}
        {flat ? (
          <p className="ix-ruler-flat">{t('ruler-flat', { defaultValue: 'No homes posted in this area yet' })}</p>
        ) : (
          <>
            <span className="ix-shade" style={{ insetInlineStart: `${pct(lo)}%`, insetInlineEnd: `${100 - pct(hi)}%` }} aria-hidden="true" />
            {(['lo', 'hi'] as const).map((which) => {
              const v = which === 'lo' ? lo : hi;
              return (
                <button
                  key={which}
                  type="button"
                  role="slider"
                  className="ix-handle"
                  data-which={which}
                  style={{ insetInlineStart: `${pct(v)}%` }}
                  aria-orientation="horizontal"
                  aria-label={which === 'lo' ? t('ruler-min', { defaultValue: 'Lowest price' }) : t('ruler-max', { defaultValue: 'Highest price' })}
                  aria-valuemin={ruler.min}
                  aria-valuemax={ruler.max}
                  aria-valuenow={v}
                  aria-valuetext={`${usd(v)} ${word}`}
                  onPointerDown={onPointerDown(which)}
                  onPointerMove={onPointerMove}
                  onPointerUp={onPointerUp}
                  onPointerCancel={onPointerUp}
                  onKeyDown={onKey(which)}
                />
              );
            })}
          </>
        )}
      </div>
      <div className="ix-ruler-ends" aria-hidden="true">
        <span>{flat ? '' : compactPrice(ruler.min)}</span>
        <span>{flat ? '' : `${compactPrice(ruler.max)}+`}</span>
      </div>
    </div>
  );
}
