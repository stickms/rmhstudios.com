/**
 * The Scala Regia figure: Bernini's colonnaded stair in forced perspective — paired columns converging on one
 * vanishing point under a barrel vault, a flight of N treads climbing between them. The treads up to `active` take
 * the sanguine ink and the current one carries its numeral. Decorative (`aria-hidden`); the steps it counts are
 * real headings beside it.
 */
import { useId, useMemo } from 'react';
import { HatchDefs, roman } from '../site/ornament';

const W = 600;
const H = 800;
const VX = 300;
const VY = 250;
const COLS = 9;
const COL_X = 210;
const FLOOR = 800;
const CAP = 330;

function pr(x: number, y: number, z: number): [number, number] {
  const s = 1 / z;
  return [Math.round((VX + (x - VX) * s) * 10) / 10, Math.round((VY + (y - VY) * s) * 10) / 10];
}

const D = { pathLength: 1, className: 'lx-draw' } as const;

export function scalaGeometry(steps: number) {
  const cols: string[] = [];
  const ribs: string[] = [];
  for (let k = 0; k < COLS; k++) {
    const z = 1 + k * 0.42;
    for (const side of [-1, 1]) {
      const x = VX + side * COL_X;
      const w = 22;
      const a = pr(x - w, FLOOR, z);
      const b = pr(x - w, CAP, z);
      const c = pr(x + w, CAP, z);
      const d = pr(x + w, FLOOR, z);
      const cap1 = pr(x - w - 10, CAP, z);
      const cap2 = pr(x + w + 10, CAP, z);
      const base1 = pr(x - w - 8, FLOOR - 16, z);
      const base2 = pr(x + w + 8, FLOOR - 16, z);
      cols.push(
        `M${a[0]} ${a[1]}L${b[0]} ${b[1]}M${d[0]} ${d[1]}L${c[0]} ${c[1]}M${cap1[0]} ${cap1[1]}L${cap2[0]} ${cap2[1]}M${base1[0]} ${base1[1]}L${base2[0]} ${base2[1]}`,
      );
    }
    const l = pr(VX - COL_X, CAP, z);
    const r = pr(VX + COL_X, CAP, z);
    const rad = Math.round((COL_X / z) * 10) / 10;
    ribs.push(`M${l[0]} ${l[1]}A${rad} ${rad} 0 0 1 ${r[0]} ${r[1]}`);
  }
  const treads: Array<{ d: string; nose: [number, number] }> = [];
  const zMax = 1 + (COLS - 1) * 0.42;
  const rise = 300 / steps;
  for (let i = 0; i < steps; i++) {
    const z0 = 1 + (i / steps) * (zMax - 1) * 0.7;
    const z1 = 1 + ((i + 1) / steps) * (zMax - 1) * 0.7;
    const yFoot = FLOOR - i * rise;
    const yTop = yFoot - rise;
    const a = pr(VX - COL_X + 30, yFoot, z0);
    const b = pr(VX + COL_X - 30, yFoot, z0);
    const c = pr(VX + COL_X - 30, yTop, z0);
    const d = pr(VX - COL_X + 30, yTop, z0);
    const e = pr(VX + COL_X - 30, yTop, z1);
    const f = pr(VX - COL_X + 30, yTop, z1);
    treads.push({
      d: `M${a[0]} ${a[1]}L${b[0]} ${b[1]}L${c[0]} ${c[1]}L${e[0]} ${e[1]}L${f[0]} ${f[1]}L${d[0]} ${d[1]}Z`,
      nose: [Math.round((c[0] + d[0]) / 2), d[1]],
    });
  }
  return { cols: cols.join(''), ribs: ribs.join(''), treads };
}

export function ScalaFigure({ steps, active, className = '' }: { steps: number; active: number; className?: string }) {
  const prefix = useId().replace(/:/g, '');
  const g = useMemo(() => scalaGeometry(steps), [steps]);
  const current = g.treads[Math.max(0, Math.min(steps - 1, active))];
  return (
    <svg className={`lx-scala ${className}`} viewBox={`0 0 ${W} ${H}`} aria-hidden focusable="false">
      <HatchDefs prefix={prefix} />
      <rect width={W} height={H} fill={`url(#${prefix}-light)`} />
      <path {...D} d={g.ribs} />
      <path {...D} d={g.cols} />
      {g.treads.map((t, i) => (
        <path
          key={i}
          d={t.d}
          className={`lx-scala__tread${i <= active ? ' is-lit' : ''}${i === active ? ' is-current' : ''}`}
          fill={i <= active ? `url(#${prefix}-x)` : 'none'}
        />
      ))}
      {current ? (
        <g transform={`translate(${current.nose[0]} ${current.nose[1] - 56})`} className="lx-scala__key">
          <path d="M-30 -24h60l-10 44h-40z" />
          <text y="7" textAnchor="middle">
            {roman(Math.max(0, active) + 1)}
          </text>
        </g>
      ) : null}
    </svg>
  );
}
