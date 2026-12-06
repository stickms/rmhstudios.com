/**
 * A fleet body in the Mews' livery: its side elevation (the same sections the
 * 3D hull is lofted from, `lib/rideshare/car-hull`) painted in coach lacquer,
 * lined in gilt, and stood on spoked wheels that can roll (`data-spin`).
 *
 * `frame="fleet"` puts every body in one box so the line-up keeps its true
 * proportions (the bike is a fifth of the helicopter); `frame="body"` fits the
 * body to its box for a card. `flip` turns the nose to face the start of the
 * line (for a procession driving that way).
 */
import { useMemo } from 'react';
import type { CarBodySpec } from '@/lib/rideshare/cars';
import { FLEET_VIEW_BOX, buildSilhouette } from '@/lib/rideshare/car-hull';

const PAD = 0.06;

/** Rounded so the server's and the browser's trigonometry print the same digits (no hydration mismatch). */
const spoke = (n: number) => Math.round(n * 1e4) / 1e4;

export function CoachSilhouette({
  spec,
  frame,
  className,
  title,
  flip = false,
  draw = false,
}: {
  spec: CarBodySpec;
  frame: 'body' | 'fleet';
  className?: string;
  /** An accessible name; omit when a caption beside it names the vehicle. */
  title?: string;
  flip?: boolean;
  /** Mark the outline for the draw-in (`data-draw`). */
  draw?: boolean;
}) {
  const s = useMemo(() => buildSilhouette(spec), [spec]);
  const pad = spec.length * PAD;
  const viewBox =
    frame === 'fleet' ? FLEET_VIEW_BOX : `${s.box.x - pad} ${s.box.y - pad} ${s.box.width + pad * 2} ${s.box.height + pad * 2}`;
  const drawProps = draw ? { 'data-draw': '', pathLength: 1 } : {};
  return (
    <svg
      viewBox={viewBox}
      className={className}
      role={title ? 'img' : undefined}
      aria-hidden={title ? undefined : true}
      focusable="false"
    >
      {title ? <title>{title}</title> : null}
      <g transform={flip ? 'scale(-1 1)' : undefined}>
        <path d={s.outline} fill="url(#rmhc-lacquer)" stroke="none" />
        <path
          d={s.outline}
          fill="none"
          stroke="url(#rmhc-gilt)"
          strokeWidth={1.6}
          strokeLinejoin="round"
          vectorEffect="non-scaling-stroke"
          {...drawProps}
        />
        {s.rotor ? (
          <g stroke="#d4af5a" strokeWidth={1.2} strokeLinecap="round">
            <line x1={s.rotor.x1} y1={s.rotor.y} x2={s.rotor.x2} y2={s.rotor.y} vectorEffect="non-scaling-stroke" />
            <line x1={s.rotor.mastX} y1={s.rotor.y} x2={s.rotor.mastX} y2={s.rotor.mastY} vectorEffect="non-scaling-stroke" />
          </g>
        ) : null}
        {s.wheels.map((w, i) => (
          <g key={i} transform={`translate(${w.cx} ${w.cy})`}>
            <g data-spin="">
              <circle r={w.r} fill="#14070a" stroke="url(#rmhc-gilt)" strokeWidth={1.8} vectorEffect="non-scaling-stroke" />
              <circle r={w.r * 0.78} fill="none" stroke="#b0172f" strokeWidth={0.8} vectorEffect="non-scaling-stroke" />
              {Array.from({ length: 10 }, (_, k) => {
                const a = (k * Math.PI) / 5;
                return (
                  <line
                    key={k}
                    x1={spoke(Math.cos(a) * w.r * 0.18)}
                    y1={spoke(Math.sin(a) * w.r * 0.18)}
                    x2={spoke(Math.cos(a) * w.r * 0.9)}
                    y2={spoke(Math.sin(a) * w.r * 0.9)}
                    stroke="#d4af5a"
                    strokeWidth={0.9}
                    vectorEffect="non-scaling-stroke"
                  />
                );
              })}
              <circle r={w.r * 0.2} fill="url(#rmhc-boss)" />
            </g>
          </g>
        ))}
      </g>
    </svg>
  );
}
