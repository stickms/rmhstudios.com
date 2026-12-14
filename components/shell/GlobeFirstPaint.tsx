/**
 * The globe's first paint: what the planet looks like before the WebGL body has drawn, and for good where it cannot
 * draw (no WebGL, scripting off). It is server-rendered, so it is on screen with the first frame.
 *
 * It draws what the body draws in its first frame (lib/globe/shader.ts) at the engine's starting pose, the identity:
 * a matte body lit from the upper left, an even halftone of dots (the land is the body's to draw), the graticule every
 * 30 degrees, one accent dot per destination where `placePoints` puts it, and the tilted orbit ring, its far half
 * behind the planet. So when the body fades in over it the ring, the lines and the destinations are already where the
 * body has them, and the change reads as the land arriving, not as one picture replacing another.
 *
 * The SVG hangs outside the disc by the body's bleed (BALL_BLEED, 11% of the diameter) so the ring fits, exactly as
 * the canvas does. Every colour is a token (globe-nav.css, THE FIRST PAINT).
 */

import { useId } from 'react';
import { placePoints } from '@/lib/globe/points';

const R = 50;
/** The canvas's extent: the disc plus the bleed on each side, in the same units (lib/globe/shader.ts BALL_EXTENT). */
const HALF = R * 1.22;
/** The orbit ring (lib/globe/shader.ts RING): radius, the angle of its long axis, its inclination. */
const RING_R = R * 1.12;
const RING_DEG = (-0.36 * 180) / Math.PI;
const RING_RY = RING_R * Math.cos(1.2);
const PARALLELS = [-60, -30, 0, 30, 60];
const MERIDIANS = [30, 60];
const smooth = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};
const n2 = (v: number) => v.toFixed(2);

export function GlobeFirstPaint({ points }: { points: number }) {
  const id = useId().replace(/[^a-zA-Z0-9_-]/g, '');
  const dots = placePoints(points).filter((p) => p.bz > 0.05);
  const ring = (front: boolean) => (
    <path
      className="globe-nav__first-ring"
      transform={`rotate(${n2(RING_DEG)})`}
      d={`M${n2(-RING_R)} 0A${n2(RING_R)} ${n2(RING_RY)} 0 0 ${front ? 0 : 1} ${n2(RING_R)} 0`}
    />
  );
  return (
    <span className="globe-nav__first" aria-hidden>
      <svg viewBox={`${-HALF} ${-HALF} ${2 * HALF} ${2 * HALF}`} focusable="false">
        <defs>
          <radialGradient id={`${id}-body`} cx="0.36" cy="0.3" r="0.78">
            <stop offset="0" className="globe-nav__first-lit" />
            <stop offset="1" className="globe-nav__first-shade" />
          </radialGradient>
          <pattern id={`${id}-dots`} width="3.4" height="3.4" patternUnits="userSpaceOnUse">
            <circle cx="1.7" cy="1.7" r="0.62" />
          </pattern>
        </defs>
        {ring(false)}
        <circle className="globe-nav__first-body" r={R} fill={`url(#${id}-body)`} />
        <circle className="globe-nav__first-dots" r={R} fill={`url(#${id}-dots)`} />
        <g className="globe-nav__first-cage" fill="none">
          {PARALLELS.map((deg) => {
            const y = -Math.sin((deg * Math.PI) / 180) * R;
            const half = Math.sqrt(R * R - y * y);
            return <line key={deg} x1={n2(-half)} x2={n2(half)} y1={n2(y)} y2={n2(y)} />;
          })}
          <line x1="0" x2="0" y1={-R} y2={R} />
          {MERIDIANS.map((deg) => (
            <ellipse key={deg} cx="0" cy="0" rx={n2(Math.sin((deg * Math.PI) / 180) * R)} ry={R} />
          ))}
        </g>
        {dots.map((p, i) => (
          <circle
            key={i}
            className="globe-nav__first-pin"
            r="3.4"
            cx={n2(p.bx * R)}
            cy={n2(p.by * R)}
            opacity={n2(smooth(0.05, 0.3, p.bz))}
          />
        ))}
        {ring(true)}
      </svg>
    </span>
  );
}
