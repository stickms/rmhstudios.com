/**
 * The coin columns, flat: one small SVG per column, each placed by CSS at its `at` along the strip (so RTL mirrors it
 * with the axis), all drawn to the same scale as the 3D scene: the strip's height is `COIN_MAX + 2.4` coin pitches,
 * the floor 0.6 of a pitch above its bottom, a coin `COIN_R` pitches in radius, seen from the scene's pitch.
 *
 * What the server sends, and what phones, reduced motion, Still, no WebGL and low-end devices keep. Decorative: the
 * amounts are the tickets' own text.
 */
import type { CSSProperties } from 'react';
import { arcColor } from '../../ui/arc-math';
import { COIN_FILL, COIN_MAX, COIN_R, coinColor, coinsFor, faceRy } from './coin-math';
import type { CoinColumnSpec } from './coin-math';

/** The still's scale, in coin pitches (the same proportions `coinSizes` gives the scene). */
const H = COIN_MAX + 2.4;
const R = COIN_R;
const FLOOR = 0.6;
const W = 2 * R + 0.2;
const RY = faceRy(R);
const PAPER = '#eef0eb';
const DEEP = '#0a1f1a';

const r2 = (n: number) => Math.round(n * 100) / 100;
const mix = (a: string, b: string, f: number) => arcColor(f, 1, a, b);

/** One coin: its side (a band with a curved foot) and its face. */
function coinPath(bottom: number, height: number) {
  const cx = W / 2;
  const yb = H - FLOOR - bottom;
  const yt = yb - height;
  const side = `M${r2(cx - R)} ${r2(yt)}V${r2(yb)}A${R} ${r2(RY)} 0 0 0 ${r2(cx + R)} ${r2(yb)}V${r2(yt)}Z`;
  return { side, cy: r2(yt) };
}

function Column({ spec, active }: { spec: CoinColumnSpec; active: boolean }) {
  const coins = coinsFor(spec.amount);
  return (
    <svg
      className="rc-coins-col"
      viewBox={`0 0 ${r2(W)} ${H}`}
      preserveAspectRatio="xMidYMax meet"
      data-ghost={spec.ghost ? '' : undefined}
      data-active={active ? '' : undefined}
      style={{ '--at': r2(spec.at * 100) / 100 } as CSSProperties}
      focusable="false"
    >
      {coins.map((c) => {
        const { side, cy } = coinPath(c.bottom, c.size * COIN_FILL);
        const ink = coinColor(c.index);
        return (
          <g key={c.index}>
            <path className="rc-coins-side" d={side} fill={spec.ghost ? 'none' : mix(ink, DEEP, 0.18)} />
            <ellipse
              className="rc-coins-face"
              cx={r2(W / 2)}
              cy={cy}
              rx={R}
              ry={r2(RY)}
              fill={spec.ghost ? 'none' : mix(ink, PAPER, 0.22)}
            />
          </g>
        );
      })}
    </svg>
  );
}

export interface CoinStillProps {
  columns: readonly CoinColumnSpec[];
  /** The column drawn raised and in mint. */
  active?: string | null;
}

export function CoinStill({ columns, active }: CoinStillProps) {
  return (
    <div className="rc-coins-still" aria-hidden="true">
      {columns.map((c) => (
        <Column key={c.id} spec={c} active={!c.ghost && c.id === active} />
      ))}
    </div>
  );
}
