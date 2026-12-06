/**
 * The ornament of the Cathedral of compute, drawn as inline SVG.
 *
 * Every piece is line work in `currentColor` (the gilt, set by CSS) with the strokes the `Draw` motion primitive
 * strokes in marked `data-draw` and carrying `pathLength="1"`, and the glass and gold leaf behind them marked
 * `data-gild`. Nothing here is a picture of decoration pasted on: the rose window's lobes are the six campuses glazed
 * by their PUE, the organ pipes are a capacity reading, the busbar is the divider because a busbar is what carries
 * power between the rooms of a hall. All of it is `aria-hidden` unless it carries data, in which case it has a label
 * and the figures are also printed as text beside it.
 *
 * Ornament frames content and never sits under body text: frames draw in the padding of their box, and the
 * full-bleed drawings sit behind display type only.
 */
import type { CSSProperties } from 'react';
import { meterUnits, METER_UNITS } from '@/lib/datacenter/campuses';

/* ── filigree corners ────────────────────────────────────────────────────── */

/**
 * One acanthus corner: a double gilt bracket, a volute rolling out of it and a leaf along each arm. CSS places four
 * of them in a frame's corners and mirrors three, so the scroll always turns inward.
 */
function CornerPiece({ className }: { className: string }) {
  return (
    <svg className={`dc-corner ${className}`} viewBox="0 0 96 96" aria-hidden="true" focusable="false">
      <path data-draw pathLength={1} d="M4 92V14Q4 4 14 4h78" />
      <path data-draw pathLength={1} d="M11 92V20q0-9 9-9h72" />
      <path data-draw pathLength={1} d="M22 58c0-22 14-36 36-36 14 0 21 11 13 18-6 5-13-1-9-6" />
      <path data-draw pathLength={1} d="M22 58c-1 10 4 16 10 16 5 0 7-6 3-9" />
      <path data-draw pathLength={1} d="M30 34c8 6 12 15 9 26-5-9-9-16-9-26z" />
      <path data-draw pathLength={1} d="M40 92c2-12 9-20 20-22-4 10-11 17-20 22zM92 40c-12 2-20 9-22 20 10-4 17-11 22-20z" />
      <circle data-gild cx="14" cy="14" r="4.5" />
      <circle data-draw pathLength={1} cx="58" cy="58" r="3" />
    </svg>
  );
}

/** The four filigree corners of a frame. The frame itself (`.dc-frame`) supplies the layered gilt borders. */
export function FrameCorners() {
  return (
    <>
      <CornerPiece className="dc-corner-ss" />
      <CornerPiece className="dc-corner-se" />
      <CornerPiece className="dc-corner-es" />
      <CornerPiece className="dc-corner-ee" />
    </>
  );
}

/* ── the busbar divider ──────────────────────────────────────────────────── */

/**
 * The divider between sections: three gilded bars, the way a busway runs between the rooms of a hall, broken at the
 * centre by a quatrefoil medallion. The bars are CSS; the medallion is drawn.
 */
export function Busbar({ className = '' }: { className?: string }) {
  return (
    <div className={`dc-busbar ${className}`.trim()} aria-hidden="true">
      <span className="dc-busbar-bars" />
      <svg className="dc-busbar-medal" viewBox="0 0 64 64" focusable="false">
        <path
          data-draw
          pathLength={1}
          d="M32 6c7 0 12 6 12 12 6 0 12 5 12 14s-6 14-12 14c0 6-5 12-12 12s-12-6-12-12c-6 0-12-5-12-14s6-14 12-14c0-6 5-12 12-12z"
        />
        <circle data-draw pathLength={1} cx="32" cy="32" r="9" />
        <circle data-gild cx="32" cy="32" r="4" />
      </svg>
      <span className="dc-busbar-bars" />
    </div>
  );
}

/* ── the rose window ─────────────────────────────────────────────────────── */

export interface RoseLobe {
  /** Short label printed in the lobe (a campus code). */
  code: string;
  /** The glass: one of the stained-glass band names in rmh-datacenter.css. */
  glass: 'sapphire' | 'emerald' | 'amber' | 'ruby' | 'amethyst';
}

const TAU = Math.PI * 2;
const pt = (r: number, a: number) => [Math.cos(a) * r, Math.sin(a) * r] as const;
const f = (n: number) => n.toFixed(2);

/**
 * A rose window whose glass is data: one lobe per entry in `lobes`, glazed by its `glass`, and an inner ring of
 * `petals` lancets of which `lit` are leafed in gold. Tracery spokes, a cusped rim and a hexafoil boss complete it.
 * Labelled by the caller (`label`), because a window that encodes figures must also say them.
 */
export function RoseWindow({
  lobes,
  petals = METER_UNITS,
  lit,
  label,
  focus,
  className = '',
}: {
  lobes: RoseLobe[];
  petals?: number;
  lit: number;
  label: string;
  /** A lobe code to hold in full colour while the others are dimmed (a campus page's own lobe). */
  focus?: string;
  className?: string;
}) {
  const n = lobes.length;
  const cusps = 32;
  const rim = Array.from({ length: cusps }, (_, i) => {
    const a0 = (i / cusps) * TAU;
    const a1 = ((i + 1) / cusps) * TAU;
    const [x0, y0] = pt(90, a0);
    const [x1, y1] = pt(90, a1);
    return `M${f(x0)} ${f(y0)}A9 9 0 0 1 ${f(x1)} ${f(y1)}`;
  }).join('');
  return (
    <svg className={`dc-rose ${className}`.trim()} viewBox="-100 -100 200 200" role="img" aria-label={label}>
      <circle data-gild className="dc-glass-ground" r="88" />
      {Array.from({ length: petals }, (_, i) => {
        const a = (i / petals) * TAU - Math.PI / 2;
        const [x0, y0] = pt(20, a);
        const [x1, y1] = pt(40, a);
        const [cx0, cy0] = pt(30, a - 0.13);
        const [cx1, cy1] = pt(30, a + 0.13);
        return (
          <path
            key={`p${i}`}
            data-gild
            className={i < lit ? 'dc-petal is-lit' : 'dc-petal'}
            d={`M${f(x0)} ${f(y0)}Q${f(cx0)} ${f(cy0)} ${f(x1)} ${f(y1)}Q${f(cx1)} ${f(cy1)} ${f(x0)} ${f(y0)}z`}
          />
        );
      })}
      {lobes.map((lobe, i) => {
        const a = (i / n) * TAU - Math.PI / 2;
        const [cx, cy] = pt(62, a);
        return (
          <g key={lobe.code} className={focus && focus !== lobe.code ? 'is-dim' : undefined}>
            <circle data-gild className={`dc-lobe dc-glass-${lobe.glass}`} cx={f(cx)} cy={f(cy)} r="22" />
            <circle data-draw pathLength={1} className="dc-lead" cx={f(cx)} cy={f(cy)} r="22" />
            <circle data-draw pathLength={1} className="dc-lead-fine" cx={f(cx)} cy={f(cy)} r="15" />
            <text className="dc-lobe-code" x={f(cx)} y={f(cy + 2.6)} textAnchor="middle">
              {lobe.code}
            </text>
          </g>
        );
      })}
      {Array.from({ length: n * 2 }, (_, i) => {
        const a = (i / (n * 2)) * TAU - Math.PI / 2 + Math.PI / n;
        const [x0, y0] = pt(42, a);
        const [x1, y1] = pt(88, a);
        return i % 2 === 0 ? (
          <path key={`s${i}`} data-draw pathLength={1} className="dc-lead-fine" d={`M${f(x0)} ${f(y0)}L${f(x1)} ${f(y1)}`} />
        ) : null;
      })}
      <circle data-draw pathLength={1} className="dc-lead" r="42" />
      <circle data-draw pathLength={1} className="dc-lead" r="18" />
      <path data-draw pathLength={1} className="dc-gilt-line" d={rim} />
      <circle data-draw pathLength={1} className="dc-gilt-line" r="96" />
      <circle data-draw pathLength={1} className="dc-gilt-line dc-thin" r="99" />
      <path
        data-gild
        className="dc-boss"
        d="M0-12c4 0 6 4 6 7 4-1 8 2 8 5s-4 6-8 5c0 3-2 7-6 7s-6-4-6-7c-4 1-8-2-8-5s4-6 8-5c0-3 2-7 6-7z"
      />
    </svg>
  );
}

/* ── organ-pipe capacity meter ───────────────────────────────────────────── */

/**
 * A capacity reading drawn as a rank of organ pipes: `units` pipes, the first `ratio × units` sounding (gilded).
 *
 * Two different warnings, and they are NOT the same control (the meter's old rule, kept):
 *  - `pressure` — the last units of a FILLING bar: committed capacity past the mark is a hall scheduled for
 *    expansion rather than sold, and the ruby belongs on the pipes that took it there.
 *  - `tone="warning"` — the whole reading is the concerning one. An efficiency bar runs the other way (fuller is
 *    better), so a pressure mark there would put the warning on the best campuses; a campus over its PUE target
 *    glazes its whole run ruby instead.
 *
 * The figure is always printed beside the pipes: a meter is a picture, and a picture is not a number.
 */
export function OrganMeter({
  label,
  value,
  ratio,
  pressure,
  tone = 'gilt',
  units = METER_UNITS,
}: {
  label: string;
  /** The figure, already formatted. */
  value: string;
  /** 0…1. */
  ratio: number;
  /** Fraction past which a sounding pipe is glazed ruby. */
  pressure?: number;
  tone?: 'gilt' | 'warning';
  units?: number;
}) {
  const lit = meterUnits(ratio, units);
  const hotFrom = tone === 'warning' ? 0 : pressure === undefined ? units : meterUnits(pressure, units);
  const w = 10;
  return (
    <div className="dc-organ">
      <div className="dc-organ-head">
        <span className="dc-organ-label">{label}</span>
        <span className="dc-organ-value">{value}</span>
      </div>
      <svg className="dc-organ-pipes" viewBox={`0 0 ${units * w} 64`} preserveAspectRatio="none" aria-hidden="true">
        {Array.from({ length: units }, (_, i) => {
          // A flat of pipes speaking from the bass end: each pipe a little shorter than the last, as a rank is voiced.
          const h = 58 - (i / Math.max(1, units - 1)) * 26;
          const x = i * w + 1.5;
          const state = i >= lit ? 'is-silent' : i >= hotFrom ? 'is-hot' : 'is-lit';
          return (
            <g key={i} className={`dc-pipe ${state}`} style={{ '--i': i } as CSSProperties}>
              <rect x={x} y={64 - h} width={w - 3} height={h - 7} rx="1" />
              <path d={`M${x} ${64 - 7}h${w - 3}l-${(w - 3) / 2 - 0.8} 7h-1.6z`} />
              <rect className="dc-pipe-mouth" x={x + 1.4} y={64 - 15} width={w - 5.8} height="2.2" />
            </g>
          );
        })}
      </svg>
    </div>
  );
}

/* ── arch head ───────────────────────────────────────────────────────────── */

/**
 * A lancet arch with a trefoil in its head, drawn across the top of a card or a panel (`.dc-arch-head`). Strokes keep
 * their width when the arch stretches to the card (`vector-effect`).
 */
export function ArchHead({ className = '' }: { className?: string }) {
  return (
    <svg
      className={`dc-arch-head ${className}`.trim()}
      viewBox="0 0 200 64"
      preserveAspectRatio="none"
      aria-hidden="true"
      focusable="false"
    >
      <path data-draw pathLength={1} vectorEffect="non-scaling-stroke" d="M2 64V40C2 20 52 3 100 2c48 1 98 18 98 38v24" />
      <path data-draw pathLength={1} vectorEffect="non-scaling-stroke" d="M10 64V42C10 25 56 11 100 10c44 1 90 15 90 32v22" />
      <path
        data-draw
        pathLength={1}
        vectorEffect="non-scaling-stroke"
        d="M100 18c6 0 9 5 8 9 5-1 9 3 9 7s-5 8-10 6c0 4-3 7-7 7s-7-3-7-7c-5 2-10-2-10-6s4-8 9-7c-1-4 2-9 8-9z"
      />
    </svg>
  );
}

/* ── platform glyphs ─────────────────────────────────────────────────────── */

export type GlyphId = 'colocation' | 'bare-metal' | 'accelerated' | 'storage' | 'resilience';

/** A line drawing for each way of buying the building, engraved like a reliquary's panel. */
export function Glyph({ id, className = '' }: { id: GlyphId; className?: string }) {
  return (
    <svg className={`dc-glyph ${className}`.trim()} viewBox="0 0 64 64" aria-hidden="true" focusable="false">
      {id === 'colocation' ? (
        <>
          <path data-draw pathLength={1} d="M8 58V14l24-8 24 8v44z" />
          <path data-draw pathLength={1} d="M16 58V20M24 58V18M32 58V16M40 58V18M48 58V20M8 30h48M8 44h48" />
        </>
      ) : null}
      {id === 'bare-metal' ? (
        <>
          <path data-draw pathLength={1} d="M10 12h44v10H10zM10 27h44v10H10zM10 42h44v10H10z" />
          <path data-draw pathLength={1} d="M16 17h14M16 32h14M16 47h14" />
          <circle data-gild cx="48" cy="17" r="2" />
          <circle data-gild cx="48" cy="32" r="2" />
          <circle data-gild cx="48" cy="47" r="2" />
        </>
      ) : null}
      {id === 'accelerated' ? (
        <>
          <path data-draw pathLength={1} d="M18 18h28v28H18z" />
          <path data-draw pathLength={1} d="M25 25h14v14H25z" />
          <path
            data-draw
            pathLength={1}
            d="M24 18V8M32 18V8M40 18V8M24 56V46M32 56V46M40 56V46M18 24H8M18 32H8M18 40H8M56 24H46M56 32H46M56 40H46"
          />
        </>
      ) : null}
      {id === 'storage' ? (
        <>
          <ellipse data-draw pathLength={1} cx="32" cy="14" rx="20" ry="6" />
          <path data-draw pathLength={1} d="M12 14v36c0 3.3 9 6 20 6s20-2.7 20-6V14" />
          <path data-draw pathLength={1} d="M12 26c0 3.3 9 6 20 6s20-2.7 20-6M12 38c0 3.3 9 6 20 6s20-2.7 20-6" />
        </>
      ) : null}
      {id === 'resilience' ? (
        <>
          <path data-draw pathLength={1} d="M6 56V30c0-9 6-16 12-18 6 2 12 9 12 18v26zM34 56V30c0-9 6-16 12-18 6 2 12 9 12 18v26z" />
          <path data-draw pathLength={1} d="M30 40h4M30 46h4" />
          <circle data-gild cx="18" cy="34" r="3" />
          <circle data-gild cx="46" cy="34" r="3" />
        </>
      ) : null}
    </svg>
  );
}
