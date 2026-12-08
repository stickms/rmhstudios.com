/**
 * RMHHomes, rent split (/homes/rent-split): the floor plan you draw on a computation pad. Each room's drawn area is its
 * private share of the rent (points = area times feature multipliers) and the hatched core across the middle is the
 * shared part, so moving the slider swells the core and shrinks the rooms: the sum can be seen. Dimension lines carry
 * the area (top) and what the room pays (bottom). The ledger beside it is the full control; the plan is the picture.
 * The rooms' rectangles are laid out by `lib/homes/plan.ts` (a squarified treemap, Bruls, Huizing and van Wijk 2000).
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import { animate } from 'framer-motion';
import { Plus, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { CopyButton } from '@/components/ui/copy-button';
import { motionStill } from '@/lib/appearance/prefs';
import { SheetRef } from '@/components/homes/chrome/SheetRef';
import { FEATURE_WEIGHTS, type RoomFeature } from '@/lib/homes/rent-split';
import { layoutPlan, remainderRooms, type Box } from '@/lib/homes/plan';
import { MAX_ROOMS, type RentSplitState } from '@/lib/homes/rent-split-url';
import { FEATURES, moneyIn, useSplitModel } from './useSplitModel';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

const SHEET = 640;
const BUILDING: Box = { x: 36, y: 36, w: 568, h: 468 };
const CELL = 16;
const LETTERS = 'ABCDEFGH';

/** Tween a list of numbers toward a target in 240ms; still motion and a changed length jump. */
function useTweened(target: number[], ms = 240): number[] {
  const [cur, setCur] = useState(target);
  const last = useRef(target);
  const key = target.join(',');
  useEffect(() => {
    const from = last.current;
    if (from.length !== target.length || motionStill() || ms === 0) {
      last.current = target;
      setCur(target);
      return;
    }
    const ctl = animate(0, 1, {
      duration: ms / 1000,
      ease: [0.2, 0, 0, 1],
      onUpdate: (k) => {
        const v = target.map((x, i) => (from[i] ?? x) + (x - (from[i] ?? x)) * k);
        last.current = v;
        setCur(v);
      },
      onComplete: () => {
        last.current = target;
        setCur(target);
      },
    });
    return () => ctl.stop();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
  return cur;
}

/** A feature's plan symbol in a 40 by 28 box. Used in the plan (translated) and on the toggles and the key. */
function Glyph({ kind }: { kind: RoomFeature }) {
  const p = { fill: 'none', stroke: 'currentColor', strokeWidth: 1.6, strokeLinejoin: 'round' as const, strokeLinecap: 'round' as const };
  switch (kind) {
    case 'private-bath':
      return (
        <g {...p}>
          <rect x="2" y="8" width="6" height="12" />
          <ellipse cx="15" cy="14" rx="7" ry="6" />
          <rect x="25" y="6" width="13" height="16" rx="2" />
          <circle cx="31.5" cy="14" r="3.2" />
        </g>
      );
    case 'balcony':
      return (
        <g {...p}>
          <rect x="3" y="9" width="34" height="11" />
          <path d="M9 20L15 9M16 20L22 9M23 20L29 9M30 20L36 9" strokeWidth="1.2" />
        </g>
      );
    case 'walk-in-closet':
      return (
        <g {...p}>
          <rect x="5" y="5" width="30" height="18" />
          <path d="M5 11H35" strokeWidth="1.2" />
          <path d="M12 11V19M20 11V19M28 11V19" strokeWidth="1.2" />
        </g>
      );
    case 'no-window':
      return (
        <g {...p}>
          <path d="M2 14H38" strokeWidth="3" />
          <path d="M9 9L15 19M9 19L15 9M17 9L23 19M17 19L23 9M25 9L31 19M25 19L31 9" strokeWidth="1.2" />
        </g>
      );
    case 'shared-wall-noise':
      return (
        <g {...p}>
          <path d="M2 14L7 6L12 22L17 6L22 22L27 6L32 22L38 14" />
        </g>
      );
  }
}

/** One dimension line, Neufert style: a line, a tick across each end and the figure on it. */
function Dim({ x1, x2, y, label, tick }: { x1: number; x2: number; y: number; label: string; tick?: boolean }) {
  return (
    <g className="sp-dim">
      <path d={`M${x1} ${y}H${x2}`} />
      <path className="sp-dim-tick" d={`M${x1 - 4} ${y + 4}L${x1 + 4} ${y - 4}M${x2 - 4} ${y + 4}L${x2 + 4} ${y - 4}`} />
      <text x={(x1 + x2) / 2} y={y - 6} textAnchor="middle">
        {label}
      </text>
      {tick && <path className="sp-dim-rem" d={`M${x2} ${y - 16}V${y - 8}`} />}
    </g>
  );
}

function clip(name: string, room: number, w: number): string {
  const max = Math.max(3, Math.floor((w - 62) / 8.2));
  void room;
  return name.length > max ? `${name.slice(0, max - 1)}…` : name;
}

export function SplitSheet({ initial, onChange }: { initial: RentSplitState; onChange?: (state: RentSplitState) => void }) {
  const m = useSplitModel(initial, onChange);
  const { t: tc } = useTranslation('c-homes');
  const lf = useLocaleFormat();
  const money = useMemo(() => moneyIn(lf.locale), [lf.locale]);
  const { t } = m;
  const [active, setActive] = useState<number | null>(null);
  const [today, setToday] = useState('');
  useEffect(() => {
    setToday(lf.date(new Date(), { day: 'numeric', month: 'short', year: 'numeric' }));
  }, [lf]);

  const points = m.details.map((d) => d.points);
  const pointsKey = points.join(',');
  const target = useMemo(() => {
    const lay = layoutPlan(points, m.shared / 100, BUILDING);
    return [lay.core, ...lay.rooms].flatMap((b) => [b.x, b.y, b.w, b.h]);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pointsKey, m.shared]);
  const live = useTweened(target);
  const lay = useMemo(() => {
    const l = layoutPlan(points, m.shared / 100, BUILDING);
    const at = (i: number): Box => ({ x: live[i * 4] ?? 0, y: live[i * 4 + 1] ?? 0, w: live[i * 4 + 2] ?? 0, h: live[i * 4 + 3] ?? 0 });
    return { core: at(0), rooms: l.rooms.map((r, k) => ({ ...r, ...at(k + 1) })) };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [live, pointsKey]);

  const rem = remainderRooms(m.totalCents, m.shared / 100, points, m.details.map((d) => d.cents));
  const cells = (BUILDING.w * BUILDING.h) / (CELL * CELL);
  const perCell = m.valid ? money(Math.round(m.totalCents / cells)) : '';
  const sharedEach = m.details[0]?.sharedCents ?? 0;
  const nf = { format: (n: number) => lf.number(n, { maximumFractionDigits: 1 }) };
  const ok = m.valid && m.sum === m.totalCents;
  const rtl = typeof document !== 'undefined' && document.documentElement.dir === 'rtl';
  void rtl;

  return (
    <div className="hm-page hm-p-split sp">
      <div className="sp-in">
        <SheetRef page="split" />
        <div className="sp-grid">
          <figure className="sp-sheet" aria-label={tc('sp-plan-label', { defaultValue: 'Floor plan: a room is drawn as large as its private share of the rent; the hatched core is the shared part' })}>
            <div className="sp-pad">
            <svg viewBox={`0 0 ${SHEET} ${SHEET}`} className="sp-svg" role="img" aria-label={tc('sp-plan-alt', { defaultValue: 'A floor plan with {{count}} rooms and a hatched shared core', count: m.rooms.length })}>
              <defs>
                <pattern id="sp-g1" width={CELL} height={CELL} patternUnits="userSpaceOnUse">
                  <path d={`M${CELL} 0H0V${CELL}`} className="sp-g-minor" />
                </pattern>
                <pattern id="sp-g5" width={CELL * 5} height={CELL * 5} patternUnits="userSpaceOnUse">
                  <path d={`M${CELL * 5} 0H0V${CELL * 5}`} className="sp-g-major" />
                </pattern>
                <pattern id="sp-hatch" width="9" height="9" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
                  <path d="M0 0V9" className="sp-hatch-line" />
                </pattern>
                <pattern id="sp-hatch-g" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(-45)">
                  <path d="M0 0V7" className="sp-hatch-grey" />
                </pattern>
              </defs>
              <rect width={SHEET} height={SHEET} className="sp-paper" />
              <rect width={SHEET} height={SHEET} fill="url(#sp-g1)" />
              <rect width={SHEET} height={SHEET} fill="url(#sp-g5)" />

              {m.valid && m.details.length > 0 && (
                <>
                  {/* the core */}
                  <rect x={lay.core.x} y={lay.core.y} width={lay.core.w} height={lay.core.h} className="sp-paper" />
                  <rect x={lay.core.x} y={lay.core.y} width={lay.core.w} height={lay.core.h} fill="url(#sp-hatch)" className="sp-core" />
                  <CoreLabel box={lay.core} pct={m.shared} each={money(sharedEach)} total={money(m.sharedTotal)} count={m.rooms.length} tc={tc} />

                  {lay.rooms.map((r) => {
                    const room = m.rooms[r.index];
                    const d = m.details[r.index];
                    if (!room || !d || r.w < 2 || r.h < 2) return null;
                    const top = r.side === 'top';
                    const feats = room.features;
                    const dw = Math.max(14, Math.min(32, r.h * 0.45, r.w * 0.4));
                    const dx = r.x + r.w - 12 - dw;
                    const edge = top ? r.y + r.h : r.y;
                    const ext = top ? r.y : r.y + r.h;
                    const ww = Math.min(48, r.w * 0.4);
                    const wx = r.x + (r.w - ww) / 2;
                    const full = r.w >= 150 && r.h >= 120;
                    const tiny = r.w < 96 || r.h < 84;
                    const symbols = FEATURES.filter((f) => feats.includes(f) && f !== 'balcony' && f !== 'no-window' && f !== 'shared-wall-noise');
                    const showSymbols = r.h >= (top ? 170 : 140) && symbols.length > 0;
                    const money1 = money(d.cents);
                    const moneyLabel = r.w >= 200 ? `${money1} / ${tc('sp-month', { defaultValue: 'month' })}` : money1;
                    const areaY = r.y + 58;
                    const moneyY = top ? r.y + r.h - 50 : r.y + r.h - 22;
                    return (
                      <g key={r.index} className={`sp-room sp-f${r.index % 3}${active === r.index ? ' is-active' : ''}`}>
                        <rect x={r.x} y={r.y} width={r.w} height={r.h} className="sp-wall" />
                        {/* balcony: a hatched strip outside the outer wall */}
                        {feats.includes('balcony') && r.w > 50 && (
                          <rect x={r.x + 10} y={top ? BUILDING.y - 16 : BUILDING.y + BUILDING.h} width={r.w - 20} height={16} className="sp-balcony" />
                        )}
                        {/* the room letter and name, in the corner */}
                        <rect x={r.x + 8} y={r.y + 10} width="22" height="22" className="sp-letter" />
                        <text x={r.x + 19} y={r.y + 26} textAnchor="middle" className="sp-letter-t">
                          {LETTERS[r.index] ?? '?'}
                        </text>
                        {!tiny && (
                          <text x={r.x + 38} y={r.y + 26} className="sp-name" style={{ unicodeBidi: 'plaintext' }}>
                            {clip(room.name || `#${r.index + 1}`, r.index, r.w)}
                          </text>
                        )}
                        {full && <Dim x1={r.x + 14} x2={r.x + r.w - 14} y={areaY} label={`${nf.format(room.area)} ft²`} />}
                        {full && <Dim x1={r.x + 14} x2={r.x + r.w - 14} y={moneyY} label={moneyLabel} tick={rem[r.index]} />}
                        {!full && (
                          <text x={r.x + r.w / 2} y={r.y + r.h / 2 + 14} textAnchor="middle" className="sp-money">
                            {money1}
                          </text>
                        )}
                        {showSymbols && (
                          <g className="sp-sym" transform={`translate(${r.x + r.w / 2 - symbols.length * 24},${r.y + r.h / 2 - 10})`}>
                            {symbols.map((f, k) => (
                              <g key={f} transform={`translate(${k * 48},0)`}>
                                <Glyph kind={f} />
                              </g>
                            ))}
                          </g>
                        )}
                        {feats.includes('shared-wall-noise') && r.h > 80 && (
                          <path className="sp-zig" d={zig(r.x + 6, r.y + r.h / 2 - 22, 44)} />
                        )}
                        {/* the outer wall: a window, or a crossed wall where there is none */}
                        {feats.includes('no-window') ? (
                          <g className="sp-nowin">
                            {[-14, 0, 14].map((o) => (
                              <path key={o} d={`M${r.x + r.w / 2 + o - 4} ${ext - 5}L${r.x + r.w / 2 + o + 4} ${ext + 5}M${r.x + r.w / 2 + o - 4} ${ext + 5}L${r.x + r.w / 2 + o + 4} ${ext - 5}`} />
                            ))}
                          </g>
                        ) : (
                          r.w > 60 && (
                            <g className="sp-win">
                              <rect x={wx} y={ext - 3.5} width={ww} height="7" className="sp-gap" />
                              <path d={`M${wx} ${ext - 2}H${wx + ww}M${wx} ${ext + 2}H${wx + ww}`} />
                            </g>
                          )
                        )}
                        {/* the door onto the core: a gap, the leaf and its swing */}
                        <g className="sp-door">
                          <rect x={dx} y={edge - 3.5} width={dw} height="7" className="sp-gap" />
                          <path d={top ? `M${dx} ${edge}V${edge - dw}` : `M${dx} ${edge}V${edge + dw}`} />
                          <path d={top ? `M${dx} ${edge - dw}A${dw} ${dw} 0 0 1 ${dx + dw} ${edge}` : `M${dx} ${edge + dw}A${dw} ${dw} 0 0 0 ${dx + dw} ${edge}`} className="sp-swing" />
                        </g>
                      </g>
                    );
                  })}
                  <rect x={BUILDING.x} y={BUILDING.y} width={BUILDING.w} height={BUILDING.h} className="sp-outer" />
                </>
              )}
              {!m.valid && (
                <text x={SHEET / 2} y={SHEET / 2} textAnchor="middle" className="sp-money">
                  {tc('sp-invalid', { defaultValue: 'Enter a rent between $1 and $100,000.' })}
                </text>
              )}
            </svg>

            <div className="sp-tb">
              <h1 className="sp-tb-title">{tc('sp-title', { defaultValue: 'Rent split' })}</h1>
              <p className="sp-tb-row">{m.valid ? tc('sp-scale', { defaultValue: 'Scale: 1 cell = {{amount}}', amount: perCell }) : '—'}</p>
              <p className="sp-tb-row" suppressHydrationWarning>
                {today || ' '}
              </p>
            </div>
            </div>
            <figcaption className="sp-key">
              <span className="sp-key-h">{tc('sp-key', { defaultValue: 'Key' })}</span>
              <span className="sp-key-i">
                <svg viewBox="0 0 40 28" aria-hidden="true">
                  <rect x="2" y="3" width="36" height="22" fill="url(#sp-hatch)" stroke="currentColor" strokeWidth="1.4" />
                </svg>
                {tc('sp-key-core', { defaultValue: 'Shared core, split evenly' })}
              </span>
              {FEATURES.map((f) => (
                <span key={f} className="sp-key-i">
                  <svg viewBox="0 0 40 28" aria-hidden="true">
                    <Glyph kind={f} />
                  </svg>
                  {m.featureLabel[f]}
                </span>
              ))}
            </figcaption>
          </figure>

          <p className="sp-lede">
            {t('rsp-page-intro', {
              defaultValue:
                'Rent = a shared part split evenly + a private part split by room points (area × feature multipliers). Change anything; the link updates so you can send it to your roommates.',
            })}
          </p>

          <aside className="sp-ledger" aria-label={tc('sp-ledger', { defaultValue: 'Ledger' })}>
            <div className="sp-led-scroll">
              <div className="sp-fields">
                <label className="sp-fl">
                  <span>{t('rs-rent', { defaultValue: 'Total monthly rent ($)' })}</span>
                  <input className="sp-field sp-num" type="number" inputMode="decimal" min={1} max={100000} step="any" value={m.rent} onChange={(e) => m.setRent(e.target.value)} />
                </label>
                <div className="sp-fl">
                  <span id="sp-shared-l">{t('rs-shared', { defaultValue: 'Shared part, split evenly: {{pct}}%', pct: m.shared })}</span>
                  <div className="sp-range">
                    <input type="range" min={0} max={90} step={5} value={m.shared} aria-labelledby="sp-shared-l" aria-valuetext={`${m.shared}%`} onChange={(e) => m.setShared(Number(e.target.value))} />
                    <i aria-hidden="true" className="sp-range-ticks" />
                  </div>
                  <small>{t('rs-shared-hint', { defaultValue: 'Kitchen, living room, the address: everyone gets the same of these.' })}</small>
                </div>
              </div>

              <ul className="sp-rows">
                {m.rooms.map((room, i) => {
                  const d = m.details[i];
                  const factors = room.features.map((f) => `× ${FEATURE_WEIGHTS[f]} ${m.featureLabel[f].toLowerCase()}`);
                  return (
                    <li key={i} className={`sp-row${active === i ? ' is-active' : ''}`} onMouseEnter={() => setActive(i)} onMouseLeave={() => setActive(null)} onFocusCapture={() => setActive(i)} onBlurCapture={() => setActive(null)}>
                      <div className="sp-row-h">
                        <span className="sp-row-letter" aria-hidden="true">
                          {LETTERS[i] ?? '?'}
                        </span>
                        <label className="sp-fl sp-grow">
                          <span>{t('rs-room-name', { defaultValue: 'Room name' })}</span>
                          <input className="sp-field" value={room.name} maxLength={24} onChange={(e) => m.patch(i, { name: e.target.value })} />
                        </label>
                        <label className="sp-fl sp-area">
                          <span>{tc('sp-area', { defaultValue: 'Area (ft²)' })}</span>
                          <input className="sp-field sp-num" type="number" inputMode="decimal" min={1} max={10000} step="any" value={room.area} onChange={(e) => m.patch(i, { area: Math.max(1, Number(e.target.value) || 1) })} />
                        </label>
                        {m.rooms.length > 2 && (
                          <button type="button" className="sp-x" aria-label={t('rs-remove', { defaultValue: 'Remove room' })} onClick={() => m.setRooms((cur) => cur.filter((_, j) => j !== i))}>
                            <Trash2 aria-hidden size={18} />
                          </button>
                        )}
                      </div>
                      <div className="sp-feats" role="group" aria-label={t('rs-features', { defaultValue: 'Room features' })}>
                        {FEATURES.map((f) => {
                          const on = room.features.includes(f);
                          return (
                            <button key={f} type="button" className="sp-feat" aria-pressed={on} onClick={() => m.patch(i, { features: on ? room.features.filter((x) => x !== f) : [...room.features, f] })}>
                              <svg viewBox="0 0 40 28" aria-hidden="true">
                                <Glyph kind={f} />
                              </svg>
                              <span>{m.featureLabel[f]}</span>
                              <b aria-hidden="true">{on ? '✓' : ''}</b>
                            </button>
                          );
                        })}
                      </div>
                      {d && (
                        <div className="sp-calc">
                          <p className="sp-pays">
                            {t('rs-pays', { defaultValue: '{{name}} pays {{amount}} / month', name: room.name || `#${i + 1}`, amount: money(d.cents) })}
                            {rem[i] && <em> {tc('sp-cent', { defaultValue: '(includes a rounding cent)' })}</em>}
                          </p>
                          <ul>
                            <li>{t('rs-d-points', { defaultValue: 'Points: {{area}} area {{factors}} = {{points}}', area: room.area, factors: factors.join(' '), points: d.points.toFixed(1) })}</li>
                            <li>{t('rs-d-shared', { defaultValue: 'Shared part: {{total}} ({{pct}}% of the rent) ÷ {{rooms}} rooms = {{amount}}', total: money(m.sharedTotal), pct: m.shared, rooms: m.rooms.length, amount: money(d.sharedCents) })}</li>
                            <li>{t('rs-d-private', { defaultValue: 'Private part: {{total}} × {{points}} ÷ {{all}} points = {{amount}}', total: money(m.privateTotal), points: d.points.toFixed(1), all: m.totalPoints.toFixed(1), amount: money(d.privateCents) })}</li>
                          </ul>
                        </div>
                      )}
                    </li>
                  );
                })}
              </ul>
              {m.rooms.length < MAX_ROOMS && (
                <button type="button" className="sp-add" onClick={() => m.setRooms((cur) => [...cur, { name: `Room ${cur.length + 1}`, area: 120, features: [] }])}>
                  <Plus aria-hidden size={18} />
                  {t('rs-add', { defaultValue: 'Add a room' })}
                </button>
              )}
              {m.valid && (
                <p className="sp-note">
                  {t('rs-check', { defaultValue: 'Amounts are rounded to whole cents so the rooms add up to exactly {{total}} (sum: {{sum}}).', total: money(m.totalCents), sum: money(m.sum) })}
                </p>
              )}
            </div>
            <div className="sp-foot" role="status" aria-live="polite">
              <div>
                <span className="sp-foot-l">{tc('sp-total', { defaultValue: 'Total' })}</span>
                <b className="sp-foot-n">{m.valid ? money(m.sum) : '—'}</b>
                <span className="sp-foot-u"> / {tc('sp-month', { defaultValue: 'month' })}</span>
                {ok && <span className="sp-foot-ok"> {tc('sp-adds-up', { defaultValue: '✓ adds up' })}</span>}
              </div>
              <CopyButton value={m.shareUrl} label={t('rs-copy', { defaultValue: 'Copy share link' })} toastOnCopy variant="default" className="sp-copy">
                <span className="sp-copy-t">{t('rs-copy', { defaultValue: 'Copy share link' })}</span>
              </CopyButton>
            </div>
          </aside>
        </div>
      </div>
    </div>
  );
}

function zig(x: number, y: number, len: number): string {
  const n = 8;
  let d = `M${x} ${y}`;
  for (let i = 1; i <= n; i++) d += `L${x + (i % 2 ? 5 : -1)} ${y + (len * i) / n}`;
  return d;
}

function CoreLabel({ box, pct, each, total, count, tc }: { box: Box; pct: number; each: string; total: string; count: number; tc: (k: string, o: Record<string, unknown>) => string }) {
  if (box.h < 20) return null;
  const line1 = tc('sp-core-1', { defaultValue: 'Shared core · {{pct}}%', pct });
  const line2 = tc('sp-core-2', { defaultValue: '{{total}} ÷ {{count}} rooms = {{each}} each', total, count, each });
  const two = box.h >= 56;
  const w = Math.min(box.w - 24, two ? 292 : 330);
  const h = two ? 44 : 24;
  const cx = box.x + box.w / 2;
  const cy = box.y + box.h / 2;
  return (
    <g className="sp-corelabel">
      <rect x={cx - w / 2} y={cy - h / 2} width={w} height={h} />
      {two ? (
        <>
          <text x={cx} y={cy - 4} textAnchor="middle" className="sp-core-h">
            {line1}
          </text>
          <text x={cx} y={cy + 14} textAnchor="middle">
            {line2}
          </text>
        </>
      ) : (
        <text x={cx} y={cy + 4.5} textAnchor="middle" className="sp-core-h">
          {`${pct}% · ${each}`}
        </text>
      )}
    </g>
  );
}
