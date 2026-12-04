import { useEffect, useRef, useState } from 'react';
import { clamp, clamp01 } from '@/lib/core/math';

/**
 * The flyover's icon (Sprint 16, 03; REF-F45, E-§2.6): a 24x24 line icon, 1px strokes, round caps, `currentColor`.
 * `amount` 0..1 morphs a flat square (the flat page) into an isometric cube (the flyover): the cube turns up to 24
 * degrees about x and 30 about y, its depth (the camera distance) closes from 19 to 13 units, and its back edges are
 * drawn at the muted token instead of a 35 % opacity. Under it a floor line and an exponential curve
 * `(e^(3.2x) - 1) / (e^3.2 - 1)` of 40 samples that ends in a 1px dot.
 *
 * Pure: the same `amount` draws the same markup, so it renders on the server and is tested as markup. `amount` is
 * driven by `useFlyoverIconAmount` below (hover, focus, or the transition's progress). The icon is decoration:
 * `aria-hidden`; the control that holds it carries the name.
 *
 * The strokes are `pathLength="1"` with `data-draw`, so a stylesheet can draw them in with `stroke-dashoffset` (the
 * dock button's arrival, `flyover-dock.css`).
 */

/** The cube's half-width in model units, in which the camera distance (19 to 13) is also measured. */
const HALF = 3.2;
/** Model units to icon units: the flat square is 9.6 wide. */
const UNIT = 4.8 / HALF;
const CENTRE_X = 12;
const CENTRE_Y = 10;
const FLOOR_Y = 21.5;
const CURVE_SAMPLES = 40;
const CURVE_RISE = 8;
const CURVE_K = 3.2;
const MAX_TURN_Y = 30;
const MAX_TURN_X = 24;
const DEPTH_FLAT = 19;
const DEPTH_CUBE = 13;

const unit = (n: number) => (Number.isFinite(n) ? clamp01(n) : 0);
const fmt = (n: number) => String(Math.round(n * 100) / 100);

type Pt = [number, number];

/** The 12 edges of a box as pairs of vertex indices; vertex i has x = bit 0, y = bit 1, z = bit 2. */
const EDGES: ReadonlyArray<readonly [number, number]> = [
  [0, 1],
  [2, 3],
  [4, 5],
  [6, 7],
  [0, 2],
  [1, 3],
  [4, 6],
  [5, 7],
  [0, 4],
  [1, 5],
  [2, 6],
  [3, 7],
];

export interface IconGeometry {
  /** The square at `amount` 0; the cube's front and side edges otherwise (one path, `M … L …` per edge). */
  front: string;
  /** The three edges meeting at the far corner; empty while the icon is flat. */
  back: string;
  floor: string;
  /** 40 samples. */
  curve: string;
  dot: Pt;
}

/** The icon's lines for an `amount`. Exported for the test. */
export function iconGeometry(amountIn: number): IconGeometry {
  const a = unit(amountIn);
  const ay = (MAX_TURN_Y * a * Math.PI) / 180;
  const ax = (MAX_TURN_X * a * Math.PI) / 180;
  const dist = DEPTH_FLAT - (DEPTH_FLAT - DEPTH_CUBE) * a;
  // The slab is as thick as it is wide only when `a` is 1: a flat square is a cube of no depth.
  const hz = HALF * a;
  const verts: Array<{ p: Pt; depth: number }> = [];
  for (let i = 0; i < 8; i += 1) {
    const x = i & 1 ? HALF : -HALF;
    const y = i & 2 ? HALF : -HALF;
    const z = i & 4 ? hz : -hz;
    // Turn about y, then about x (y is down on screen, so +x tilts the top away).
    const x1 = x * Math.cos(ay) + z * Math.sin(ay);
    const z1 = -x * Math.sin(ay) + z * Math.cos(ay);
    const y2 = y * Math.cos(ax) - z1 * Math.sin(ax);
    const z2 = y * Math.sin(ax) + z1 * Math.cos(ax);
    const k = dist / (dist - z2);
    verts.push({ p: [CENTRE_X + x1 * k * UNIT, CENTRE_Y + y2 * k * UNIT], depth: z2 });
  }
  const seg = (i: number, j: number) => {
    const [x1, y1] = verts[i]!.p;
    const [x2, y2] = verts[j]!.p;
    return `M${fmt(x1)} ${fmt(y1)}L${fmt(x2)} ${fmt(y2)}`;
  };
  let front: string;
  let back = '';
  if (a === 0) {
    // The square: its four edges are the front face's (z = -hz); the 12-edge box would draw each twice.
    front = `M${fmt(verts[0]!.p[0])} ${fmt(verts[0]!.p[1])}L${fmt(verts[1]!.p[0])} ${fmt(verts[1]!.p[1])}L${fmt(verts[3]!.p[0])} ${fmt(verts[3]!.p[1])}L${fmt(verts[2]!.p[0])} ${fmt(verts[2]!.p[1])}Z`;
  } else {
    // The corner farthest from the viewer (the least depth: nearer corners are larger): the three edges that meet there are behind the solid.
    let far = 0;
    verts.forEach((v, i) => {
      if (v.depth < verts[far]!.depth) far = i;
    });
    const frontEdges: string[] = [];
    const backEdges: string[] = [];
    for (const [i, j] of EDGES) (i === far || j === far ? backEdges : frontEdges).push(seg(i, j));
    front = frontEdges.join('');
    back = backEdges.join('');
  }
  const x0 = 2;
  const x1 = 22;
  const pts: Pt[] = [];
  for (let n = 0; n < CURVE_SAMPLES; n += 1) {
    const u = n / (CURVE_SAMPLES - 1);
    const h = (Math.exp(CURVE_K * u) - 1) / (Math.exp(CURVE_K) - 1);
    pts.push([x0 + (x1 - x0) * u, FLOOR_Y - CURVE_RISE * h]);
  }
  const curve = pts.map(([x, y], n) => `${n === 0 ? 'M' : 'L'}${fmt(x)} ${fmt(y)}`).join('');
  return {
    front,
    back,
    floor: `M${x0} ${FLOOR_Y}L${x1} ${FLOOR_Y}`,
    curve,
    dot: pts[pts.length - 1]!,
  };
}

export function FlyoverIcon({
  amount = 0,
  size = 24,
  className,
}: {
  amount?: number;
  size?: number;
  className?: string;
}) {
  const g = iconGeometry(amount);
  const stroke = { fill: 'none', strokeWidth: 1, strokeLinecap: 'round', strokeLinejoin: 'round' } as const;
  return (
    <svg
      viewBox="0 0 24 24"
      width={size}
      height={size}
      aria-hidden="true"
      focusable="false"
      className={className}
      data-fly-icon=""
      data-amount={fmt(unit(amount))}
      stroke="currentColor"
    >
      {g.back ? (
        <path
          d={g.back}
          {...stroke}
          pathLength={1}
          vectorEffect="non-scaling-stroke"
          style={{ stroke: 'var(--site-text-muted)' }}
          data-draw=""
          data-part="back"
        />
      ) : null}
      <path d={g.front} {...stroke} pathLength={1} vectorEffect="non-scaling-stroke" data-draw="" data-part="front" />
      <path d={g.floor} {...stroke} pathLength={1} vectorEffect="non-scaling-stroke" data-draw="" data-part="floor" />
      <path d={g.curve} {...stroke} pathLength={1} vectorEffect="non-scaling-stroke" data-draw="" data-part="curve" />
      <circle cx={g.dot[0]} cy={g.dot[1]} r={0.5} fill="currentColor" stroke="none" data-part="dot" />
    </svg>
  );
}

/** The icon morphs over 600 ms (1/600 per ms), in 12 steps. */
export const ICON_MORPH_MS = 600;
export const ICON_STEPS = 12;

/** One step toward `target` (0 or 1), as the hook takes it. Exported for the test. */
export function stepToward(current: number, target: number): number {
  const d = 1 / ICON_STEPS;
  if (Math.abs(target - current) <= d + 1e-9) return target;
  return clamp(current + Math.sign(target - current) * d, 0, 1);
}

/**
 * The icon's `amount`: eases to 1 while `active` (hover or focus) and back to 0, 1/600 per ms in 12 discrete steps, a
 * timeout per step that ends at the target (a response to input, not a loop at rest). While `progress` is a number
 * (the flyover's transition, raised on the bridge) the amount follows it instead. Not the scheduler's: the engine
 * may not be loaded when the icon is on the page.
 */
export function useFlyoverIconAmount(active: boolean, progress: number | null = null): number {
  const [amount, setAmount] = useState(0);
  const current = useRef(0);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const following = progress !== null;
  useEffect(() => {
    if (following) return;
    const target = active ? 1 : 0;
    const tick = () => {
      current.current = stepToward(current.current, target);
      setAmount(current.current);
      timer.current = current.current === target ? null : setTimeout(tick, ICON_MORPH_MS / ICON_STEPS);
    };
    timer.current = setTimeout(tick, 0);
    return () => {
      if (timer.current) clearTimeout(timer.current);
      timer.current = null;
    };
  }, [active, following]);
  return following ? unit(progress as number) : amount;
}
