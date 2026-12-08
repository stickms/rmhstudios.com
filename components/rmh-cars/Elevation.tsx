/**
 * A body's side elevation as a drawing: ink outline, wheel circles, a ground line and (optionally) a dimension line
 * under its length. The same sections the 3D hull is lofted from (`lib/rideshare/car-hull`), so it cannot drift from
 * the body. Colours are `currentColor` and the page's `--pg-*` variables: nothing is lacquered or gilt.
 *
 * `frame="fleet"` puts every body in one box (the bike is a fifth of the helicopter); `frame="body"` fits one body.
 */
import { useMemo } from 'react';
import type { CarBodySpec } from '@/lib/rideshare/cars';
import { buildSilhouette } from '@/lib/rideshare/car-hull';

const DIM_GAP = 0.55;
/**
 * One box for the whole fleet, at the scale every body shares: wide enough for the longest body (6.4 m), tall enough
 * for the roof of the tallest car. The helicopter's rotor disc runs past the box and is clipped: its mast and cabin,
 * not its blades, are what the sheet compares.
 */
const ROW_RADIUS = 3.6;
const ROW_HEIGHT = 3.1;

export function Elevation({
  spec,
  frame,
  dims = false,
  title,
  className,
  strokeWidth = 1.5,
}: {
  spec: CarBodySpec;
  frame: 'fleet' | 'body';
  /** Draw the length dimension line under the ground line. */
  dims?: boolean;
  title?: string;
  className?: string;
  strokeWidth?: number;
}) {
  const s = useMemo(() => buildSilhouette(spec), [spec]);
  const pad = frame === 'body' ? spec.length * 0.08 : 0;
  const box =
    frame === 'fleet'
      ? { x: -ROW_RADIUS, y: -ROW_HEIGHT, w: ROW_RADIUS * 2, h: ROW_HEIGHT + (dims ? DIM_GAP + 0.25 : 0.12) }
      : { x: s.box.x - pad, y: s.box.y - pad, w: s.box.width + pad * 2, h: s.box.height + pad * 2 + (dims ? DIM_GAP + 0.25 : 0) };
  const half = spec.length / 2;
  const y = DIM_GAP;
  return (
    <svg
      viewBox={`${box.x} ${box.y} ${box.w} ${box.h}`}
      className={className}
      role={title ? 'img' : undefined}
      aria-hidden={title ? undefined : true}
      focusable="false"
      preserveAspectRatio="xMidYMax meet"
      style={{ overflow: 'hidden' }}
      fill="none"
      stroke="currentColor"
      strokeLinejoin="round"
      strokeLinecap="round"
    >
      {title ? <title>{title}</title> : null}
      <path d={s.outline} strokeWidth={strokeWidth} vectorEffect="non-scaling-stroke" />
      {s.rotor ? (
        <g strokeWidth={strokeWidth}>
          <line x1={s.rotor.x1} y1={s.rotor.y} x2={s.rotor.x2} y2={s.rotor.y} vectorEffect="non-scaling-stroke" />
          <line x1={s.rotor.mastX} y1={s.rotor.y} x2={s.rotor.mastX} y2={s.rotor.mastY} vectorEffect="non-scaling-stroke" />
        </g>
      ) : null}
      {s.wheels.map((w, i) => (
        <g key={i} strokeWidth={strokeWidth}>
          <circle cx={w.cx} cy={w.cy} r={w.r} vectorEffect="non-scaling-stroke" />
          <circle cx={w.cx} cy={w.cy} r={w.r * 0.3} vectorEffect="non-scaling-stroke" />
        </g>
      ))}
      <line x1={box.x} y1={0} x2={box.x + box.w} y2={0} strokeWidth={0.75} vectorEffect="non-scaling-stroke" opacity={0.55} />
      {dims ? (
        <g strokeWidth={1} vectorEffect="non-scaling-stroke">
          <line x1={-half} y1={y} x2={half} y2={y} vectorEffect="non-scaling-stroke" />
          <line x1={-half} y1={y - 0.18} x2={-half} y2={y + 0.18} vectorEffect="non-scaling-stroke" />
          <line x1={half} y1={y - 0.18} x2={half} y2={y + 0.18} vectorEffect="non-scaling-stroke" />
          <path d={`M${-half + 0.28} ${y - 0.1}L${-half} ${y}L${-half + 0.28} ${y + 0.1}M${half - 0.28} ${y - 0.1}L${half} ${y}L${half - 0.28} ${y + 0.1}`} vectorEffect="non-scaling-stroke" />
        </g>
      ) : null}
    </svg>
  );
}
