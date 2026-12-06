/**
 * A campus's hall, drawn.
 *
 * The lines are a projection of the real lofted surface from
 * `lib/datacenter/hall-hull.ts` — the same `lib/loft/grid.ts` the RMH family of
 * cars and the RMH Fashion figure are built from, closed at both ends so it is
 * one genus-0 surface. So this is not a picture of a building shaped like the
 * spec; it IS the spec, seen from a decided angle.
 *
 * ## Why it is SVG and not a WebGL stage
 *
 * A hall is not chosen and not dressed, so it does not need a turntable, and a
 * three.js scene here would cost a vendor chunk to rotate a shed. What it keeps
 * from the glass is the part that carries meaning: the three ink tiers of the
 * cage (majors, bays, runs), and depth — the far side of the hull is drawn
 * weaker than the near side, which is how the net reads as one volume. In the
 * Cathedral of compute the ribs are the vault of a nave: the ink is
 * `currentColor`, the gilt, and every wire carries `data-draw` so the `Draw`
 * primitive can stroke the hall in rib by rib.
 */

import { useMemo } from 'react';
import { hallWireframe, type HallSpec } from '@/lib/datacenter/hall-hull';

interface HallDiagramProps {
  spec: HallSpec;
  /** The accessible description — what this hall is. Already translated. Empty for a decorative copy. */
  label: string;
  className?: string;
}

/** Ink per tier: [stroke width, opacity at the near limb]. */
const TIERS: Record<string, [number, number]> = {
  major: [3.4, 1],
  bay: [2, 0.72],
  run: [1.6, 0.44],
};

export function HallDiagram({ spec, label, className }: HallDiagramProps) {
  const wf = useMemo(() => hallWireframe(spec), [spec]);

  return (
    <svg
      viewBox={wf.viewBox}
      className={className}
      preserveAspectRatio="xMidYMid meet"
      {...(label ? { role: 'img', 'aria-label': label } : { 'aria-hidden': true })}
    >
      {wf.wires.map((w, i) => {
        const [width, peak] = TIERS[w.kind];
        return (
          <polyline
            key={i}
            data-draw
            pathLength={1}
            points={w.points}
            fill="none"
            stroke="currentColor"
            strokeWidth={width}
            strokeLinecap="round"
            strokeLinejoin="round"
            // Depth, not decoration: the far side of the hull is the same ink
            // at a third of the strength, which is the only reason the net
            // reads as a solid.
            strokeOpacity={(peak * (0.42 + 0.58 * w.depth)).toFixed(3)}
          />
        );
      })}
    </svg>
  );
}
