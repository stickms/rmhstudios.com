/**
 * The capabilities as an instrument maker's cabinet: six brass faceplates on the lapis, joined by oxblood silk cords in
 * the order of the research loop. Cabinet is a snap track (arrow keys, drag, previous and next, a counter); List is the
 * same six in loop order as rows, and is what a phone opens on. Each faceplate carries a readout computed from the site's
 * own maths with a fixed seed (`math/readouts.ts`). Hovering or focusing a plate lights its jack and thickens its two
 * cords; Enter opens it.
 */
import { useEffect, useRef, useState } from 'react';
import { useNavigate, useSearch } from '@tanstack/react-router';
import type { KeyboardEvent as ReactKeyboardEvent, PointerEvent as ReactPointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import type { CapabilityId } from '@/lib/deeplink/site';
import { useCapabilityList } from '../data/capabilities';
import type { RackReadouts } from '../math/readouts';
import { DlLink } from '../shared';
import { TitleBand, ViewToggle } from '../pieces';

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
  const [at, setAt] = useState(0);
  const rack = useRef<HTMLDivElement>(null);
  const track = useRef<HTMLDivElement>(null);
  const drag = useRef<{ x: number; left: number } | null>(null);

  // The view lives in the URL; with none, a phone opens on the list and wider screens on the cabinet.
  const { view: asked } = useSearch({ from: '/deeplink/capabilities/' });
  const navigate = useNavigate();
  const [phone, setPhone] = useState(false);
  useEffect(() => {
    const mq = window.matchMedia('(max-width: 599px)');
    const on = () => setPhone(mq.matches);
    on();
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  }, []);
  const effective = asked ?? (phone ? 'list' : 'cabinet');
  const choose = (v: 'cabinet' | 'list') => void navigate({ to: '/deeplink/capabilities', search: { view: v }, replace: true, resetScroll: false });

  // Draw the cords from where the jacks actually are, and again whenever the rack changes size.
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
        if (a && b && box.width > 0) next.push({ d: hang(a.x, a.y, b.x, b.y), from: i });
      }
      setCables(next);
    };
    draw();
    const ro = new ResizeObserver(draw);
    ro.observe(el);
    return () => ro.disconnect();
  }, [caps.length]);

  // Which plate is nearest the middle of the track, for the counter.
  useEffect(() => {
    const el = track.current;
    if (!el) return;
    const onScroll = () => {
      const mid = el.getBoundingClientRect();
      const centre = mid.left + mid.width / 2;
      let best = 0;
      let bestD = Infinity;
      el.querySelectorAll<HTMLElement>('.cb-plate').forEach((p, i) => {
        const r = p.getBoundingClientRect();
        const d = Math.abs(r.left + r.width / 2 - centre);
        if (d < bestD) {
          bestD = d;
          best = i;
        }
      });
      setAt(best);
    };
    onScroll();
    el.addEventListener('scroll', onScroll, { passive: true });
    return () => el.removeEventListener('scroll', onScroll);
  }, []);

  const go = (i: number) => {
    const n = Math.max(0, Math.min(caps.length - 1, i));
    const plate = track.current?.querySelectorAll<HTMLElement>('.cb-plate')[n];
    const still = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    plate?.scrollIntoView({ behavior: still ? 'auto' : 'smooth', inline: 'center', block: 'nearest' });
  };
  const onKey = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    if (e.target !== e.currentTarget) return;
    const rtl = getComputedStyle(e.currentTarget).direction === 'rtl';
    if (e.key === 'Home') go(0);
    else if (e.key === 'End') go(caps.length - 1);
    else if (e.key === 'ArrowRight') go(at + (rtl ? -1 : 1));
    else if (e.key === 'ArrowLeft') go(at + (rtl ? 1 : -1));
    else return;
    e.preventDefault();
  };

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
  const activeName = activeIndex >= 0 ? caps[activeIndex]!.name : '';
  return (
    <div className="cb" data-mode={asked ?? 'auto'}>
      <TitleBand
        size="sm"
        className="cb-head"
        title={<span className="cb-h1">{t('caps.title', { defaultValue: 'Capabilities' })}</span>}
        lede={t('caps.lede', {
          defaultValue:
            'Each capability is a piece of the research loop with a method, an evaluation and stated limits. None of them touches a person directly: they work on designs, simulations, datasets and drafts.',
        })}
      >
        <ViewToggle
          className="cb-toggle"
          label={t('caps.view-label', { defaultValue: 'View' })}
          value={effective}
          options={[
            { id: 'cabinet', label: t('caps.view-cabinet', { defaultValue: 'Cabinet' }) },
            { id: 'list', label: t('caps.view-list', { defaultValue: 'List' }) },
          ]}
          onChange={choose}
        />
      </TitleBand>
      <p className="dl-sr" role="status" aria-live="polite">
        {activeName ? t('caps.active-live', { defaultValue: '{{name}}: active', name: activeName }) : ''}
      </p>

      <section className="cb-cabinet" aria-label={t('caps.view-cabinet', { defaultValue: 'Cabinet' })}>
        <div
          ref={track}
          className="cb-track"
          role="region"
          tabIndex={0}
          aria-label={t('caps.track-2', { defaultValue: 'The six capabilities in the order of the loop. Use the arrow keys, drag, or the buttons below.' })}
          onKeyDown={onKey}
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
                    data-dl-leaf="brass"
                    data-on={on || undefined}
                    onMouseEnter={() => setActive(c.id)}
                    onMouseLeave={() => setActive(null)}
                    onFocus={() => setActive(c.id)}
                    onBlur={() => setActive(null)}
                  >
                    <span className="cb-screw cb-screw-a" aria-hidden="true" />
                    <span className="cb-screw cb-screw-b" aria-hidden="true" />
                    <p className="cb-code">
                      <span className="dl-fig">{`DL-${String(i + 1).padStart(2, '0')}`}</span>
                      <span aria-hidden="true" className="dl-sc">
                        {t('caps.stage', { defaultValue: 'Stage {{n}} of {{total}}', n: i + 1, total: caps.length })}
                      </span>
                    </p>
                    <h2 className="cb-name dl-sc">
                      <DlLink to={`/deeplink/capabilities/${c.id}`} className="cb-link">
                        {c.name}
                      </DlLink>
                    </h2>
                    <p className="cb-motto">{c.motto}</p>
                    <p className="cb-sum">{c.summary}</p>
                    <div className="cb-panel" role="group" aria-label={`${r.tag} ${r.value} ${r.unit}`} data-dl-leaf="enamel">
                      <span className="cb-tag dl-fig" aria-hidden="true">
                        {r.tag}
                      </span>
                      <span className="cb-val dl-fig" aria-hidden="true">
                        <bdi dir="ltr">{r.value}</bdi>
                      </span>
                      <span className="cb-unit dl-fig" aria-hidden="true">
                        <bdi dir="ltr">{r.unit}</bdi>
                      </span>
                    </div>
                    <p className="cb-sim dl-sc" aria-hidden="true">
                      <span className="cb-glyph" />
                      {t('caps.simulated', { defaultValue: 'Simulated' })}
                    </p>
                    <span className="cb-jack cb-jack-in" data-jack={`${i}-in`} aria-hidden="true">
                      <i className="dl-sc">{t('caps.jack-in', { defaultValue: 'In' })}</i>
                    </span>
                    <span className="cb-jack cb-jack-out" data-jack={`${i}-out`} aria-hidden="true">
                      <i className="dl-sc">{t('caps.jack-out', { defaultValue: 'Out' })}</i>
                      <b className="cb-act dl-sc">{on ? t('caps.active', { defaultValue: 'Active' }) : ''}</b>
                    </span>
                  </li>
                );
              })}
            </ol>
            <svg className="cb-cables" aria-hidden="true" focusable="false">
              {cables.map((c) => (
                <g key={c.from} data-on={c.from === activeIndex || c.from + 1 === activeIndex || undefined}>
                  <path className="cb-cord-edge" d={c.d} />
                  <path className="cb-cord" pathLength={1} d={c.d} />
                </g>
              ))}
            </svg>
          </div>
        </div>
        <div className="cb-pager">
          <button type="button" className="cb-step" onClick={() => go(at - 1)} disabled={at === 0} aria-label={t('caps.prev', { defaultValue: 'Previous plate' })}>
            <span aria-hidden="true" className="cb-arrow cb-arrow-prev" />
          </button>
          <p className="cb-count dl-fig" aria-live="polite">
            {t('caps.count', { defaultValue: '{{n}} of {{total}}', n: at + 1, total: caps.length })}
          </p>
          <button type="button" className="cb-step" onClick={() => go(at + 1)} disabled={at === caps.length - 1} aria-label={t('caps.next', { defaultValue: 'Next plate' })}>
            <span aria-hidden="true" className="cb-arrow cb-arrow-next" />
          </button>
        </div>
      </section>

      <section className="cb-rows-wrap" aria-label={t('caps.view-list', { defaultValue: 'List' })}>
        <p className="cb-caption">{t('caps.list-caption', { defaultValue: 'In the order of the loop: each capability hands its result to the next.' })}</p>
        <ol className="cb-rows">
          {caps.map((c, i) => {
            const r = readouts[c.id];
            return (
              <li key={c.id} className="cb-row">
                <span className="cb-row-n dl-fig" aria-hidden="true">{i + 1}</span>
                <h2 className="cb-row-name dl-sc">
                  <DlLink to={`/deeplink/capabilities/${c.id}`}>{c.name}</DlLink>
                </h2>
                <p className="cb-row-motto">{c.motto}</p>
                <p className="cb-row-read dl-fig">
                  <bdi dir="ltr">
                    <span>{r.tag}</span> <b>{r.value}</b> <span>{r.unit}</span>
                  </bdi>
                </p>
              </li>
            );
          })}
        </ol>
      </section>

      <footer className="cb-foot">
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
