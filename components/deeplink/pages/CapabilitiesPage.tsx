/**
 * The capabilities as a rack of six instruments patched into one signal chain, in the order of the research loop.
 * A snap track of faceplates (a vertical stack at phone width) with cables looping from each module's OUT jack to the
 * next one's IN jack. Each faceplate carries a readout computed from the site's own maths with a fixed seed
 * (`math/readouts.ts`). Hovering or focusing a module lights its LED and thickens its two cables; Enter opens it.
 */
import { useEffect, useRef, useState } from 'react';
import type { PointerEvent as ReactPointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import type { CapabilityId } from '@/lib/deeplink/site';
import { useCapabilityList } from '../data/capabilities';
import type { RackReadouts } from '../math/readouts';
import { DlLink } from '../shared';

interface Cable {
  d: string;
  /** The module this cable runs out of; it lights with that module and the next. */
  from: number;
}

/** A hanging cable between two points: a cubic whose control points sag, so it reads as slack and not as a wire. */
function hang(x1: number, y1: number, x2: number, y2: number): string {
  const horizontal = Math.abs(x2 - x1) >= Math.abs(y2 - y1);
  const sag = 36;
  if (horizontal) return `M${x1} ${y1}C${x1 + (x2 - x1) * 0.35} ${y1 + sag},${x2 - (x2 - x1) * 0.35} ${y2 + sag},${x2} ${y2}`;
  return `M${x1} ${y1}C${x1 + sag} ${y1 + (y2 - y1) * 0.4},${x2 + sag} ${y2 - (y2 - y1) * 0.4},${x2} ${y2}`;
}

export function CapabilitiesPage({ readouts }: { readouts: RackReadouts }) {
  const { t } = useTranslation('c-deeplink');
  const caps = useCapabilityList();
  const [active, setActive] = useState<CapabilityId | null>(null);
  const [cables, setCables] = useState<Cable[]>([]);
  const rack = useRef<HTMLDivElement>(null);
  const track = useRef<HTMLDivElement>(null);
  const drag = useRef<{ x: number; left: number } | null>(null);

  // Draw the cables from where the jacks actually are, and again whenever the rack changes size.
  useEffect(() => {
    const el = rack.current;
    if (!el) return;
    const draw = () => {
      const box = el.getBoundingClientRect();
      const jack = (i: number, dir: 'in' | 'out') => {
        const j = el.querySelector<HTMLElement>(`[data-jack="${i}-${dir}"]`);
        if (!j) return null;
        const r = j.getBoundingClientRect();
        return { x: r.left - box.left + r.width / 2, y: r.top - box.top + r.height / 2 };
      };
      const next: Cable[] = [];
      for (let i = 0; i < caps.length - 1; i++) {
        const a = jack(i, 'out');
        const b = jack(i + 1, 'in');
        if (a && b) next.push({ d: hang(a.x, a.y, b.x, b.y), from: i });
      }
      setCables(next);
    };
    draw();
    const ro = new ResizeObserver(draw);
    ro.observe(el);
    return () => ro.disconnect();
  }, [caps.length]);

  const onDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (e.pointerType !== 'mouse' || !track.current || (e.target as HTMLElement).closest('a')) return;
    drag.current = { x: e.clientX, left: track.current.scrollLeft };
    track.current.setPointerCapture(e.pointerId);
    track.current.dataset.dragging = '';
  };
  const onMove = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (drag.current && track.current) track.current.scrollLeft = drag.current.left - (e.clientX - drag.current.x);
  };
  const onUp = () => {
    drag.current = null;
    if (track.current) delete track.current.dataset.dragging;
  };

  const activeIndex = caps.findIndex((c) => c.id === active);
  return (
    <div className="cb">
      <header className="cb-head">
        <h1 className="cb-h1">{t('caps.rack', { defaultValue: 'The rack' })}</h1>
        <p className="cb-lede">
          {t('caps.lede', {
            defaultValue:
              'Each capability is a piece of the research loop with a method, an evaluation and stated limits. None of them touches a person directly: they work on designs, simulations, datasets and drafts.',
          })}
        </p>
      </header>

      <div
        ref={track}
        className="cb-track"
        role="region"
        tabIndex={0}
        aria-label={t('caps.track', { defaultValue: 'The six capabilities, left to right in the order of the loop. Scroll sideways, drag, or use the arrow keys.' })}
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={onUp}
        onPointerCancel={onUp}
      >
        <div ref={rack} className="cb-rack" data-active={active ?? undefined}>
          <ol className="cb-list">
          {caps.map((c, i) => {
            const r = readouts[c.id];
            const on = active === c.id;
            return (
              <li
                key={c.id}
                className="cb-plate"
                data-on={on || undefined}
                onMouseEnter={() => setActive(c.id)}
                onMouseLeave={() => setActive(null)}
                onFocus={() => setActive(c.id)}
                onBlur={() => setActive(null)}
              >
                <span className="cb-screw cb-screw-a" aria-hidden="true" />
                <span className="cb-screw cb-screw-b" aria-hidden="true" />
                <p className="cb-code">
                  <span>{`DL-${String(i + 1).padStart(2, '0')}`}</span>
                  <span aria-hidden="true">{t('caps.stage', { defaultValue: 'Stage {{n}} of {{total}}', n: i + 1, total: caps.length })}</span>
                </p>
                <h2 className="cb-name">
                  <DlLink to={`/deeplink/capabilities/${c.id}`} className="cb-link">
                    {c.name}
                  </DlLink>
                </h2>
                <p className="cb-motto">{c.motto}</p>
                <p className="cb-sum">{c.summary}</p>
                <div className="cb-panel" role="group" aria-label={`${r.tag} ${r.value} ${r.unit}`}>
                  <span className="cb-led" aria-hidden="true" />
                  <span className="cb-tag" aria-hidden="true">
                    {r.tag}
                  </span>
                  <span className="cb-val" aria-hidden="true">
                    {r.value}
                  </span>
                  <span className="cb-unit" aria-hidden="true">
                    {r.unit}
                  </span>
                  <span className="cb-sel" aria-hidden="true">
                    {on ? t('caps.sel', { defaultValue: 'SELECTED' }) : t('caps.sim', { defaultValue: 'SIMULATED' })}
                  </span>
                </div>
                <span className="cb-jack cb-jack-in" data-jack={`${i}-in`} aria-hidden="true">
                  <i>{t('caps.in', { defaultValue: 'IN' })}</i>
                </span>
                <span className="cb-jack cb-jack-out" data-jack={`${i}-out`} aria-hidden="true">
                  <i>{t('caps.out', { defaultValue: 'OUT' })}</i>
                </span>
              </li>
            );
          })}
          </ol>
          <svg className="cb-cables" aria-hidden="true" focusable="false">
            {cables.map((c) => (
              <path key={c.from} pathLength={1} d={c.d} data-on={c.from === activeIndex || c.from + 1 === activeIndex || undefined} />
            ))}
          </svg>
        </div>
      </div>

      <footer className="cb-foot">
        <ul className="cb-key" aria-label={t('caps.key', { defaultValue: 'Key' })}>
          <li>
            <b>IN</b> {t('caps.key-in', { defaultValue: 'what the module reads' })}
          </li>
          <li>
            <b>OUT</b> {t('caps.key-out', { defaultValue: 'what it hands on' })}
          </li>
          <li>
            <b>●</b> {t('caps.key-led', { defaultValue: 'a readout computed here, from a fixed seed' })}
          </li>
          <li className="cb-key-scroll">
            <b aria-hidden="true">⟷</b> {t('caps.key-scroll', { defaultValue: 'six modules: scroll sideways, drag, or use the arrow keys' })}
          </li>
        </ul>
        <p className="cb-onward">
          <DlLink to="/deeplink/co-scientist" className="cb-more">
            {t('caps.next-co-line', { defaultValue: 'How the capabilities chain into one loop.' })}
          </DlLink>
          <DlLink to="/deeplink/methods" className="cb-more">
            {t('caps.next-methods-line', { defaultValue: 'The evaluation rules every capability follows.' })}
          </DlLink>
        </p>
      </footer>
    </div>
  );
}

