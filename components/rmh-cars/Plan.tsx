/**
 * A body of the Mews seen from above, nose up: the plan view of the same sections the side elevation and the 3D hull
 * are lofted from (`sectionAt`), at true scale (1 SVG unit = 1 metre). The roof stands where the glasshouse does in
 * the elevation; the windscreen and rear glass are the first and last of it; tyres stand outside the body at each
 * axle's track; the helicopter's rotor is a translucent disc, the bicycle a frame with bars. Colours come from the same
 * `data-livery` groups as `Coachwork` (rmh-cars.css), so a body is one livery in both views.
 *
 * Size it with `--cw-m` (pixels per metre): two bodies drawn with the same value stand in true relative scale.
 */
import { useMemo } from 'react';
import { rotorHub, sectionAt } from '@/lib/rideshare/car-hull';
import type { CarBodySpec } from '@/lib/rideshare/cars';

const SAMPLES = 40;
const r3 = (n: number) => Math.round(n * 1000) / 1000;
const pts = (a: [number, number][]) => a.map(([x, y]) => `${r3(x)},${r3(y)}`).join('L');

export interface PlanBox {
  viewBox: string;
  /** The drawing's width and height in metres. */
  width: number;
  height: number;
}

/** The viewBox of a body's plan, nose up, centred on the body's middle. */
export function planBox(spec: CarBodySpec): PlanBox {
  let hw = 0;
  for (let i = 0; i <= 12; i++) hw = Math.max(hw, sectionAt(spec, i / 12).halfWidth);
  for (const a of spec.axles) hw = Math.max(hw, a.halfTrack + 0.16);
  let half = spec.length / 2;
  let wide = hw;
  if (spec.rotor) {
    const hub = rotorHub(spec.rotor, spec);
    // The disc is drawn about the mast: its radius sets the plan's width, and its reach fore and aft the length.
    wide = Math.max(wide, spec.rotor.radius);
    half = Math.max(half, Math.abs(hub.x) + spec.rotor.radius);
  }
  const pad = 0.12;
  const width = r3(wide * 2 + pad * 2);
  const height = r3(half * 2 + pad * 2);
  return { viewBox: `${r3(-wide - pad)} ${r3(-half - pad)} ${width} ${height}`, width, height };
}

export function Plan({ spec, livery, className, title }: { spec: CarBodySpec; livery: string; className?: string; title?: string }) {
  const g = useMemo(() => {
    const single = spec.axles.some((a) => a.halfTrack === 0);
    // Nose up: model +x (nose) is plan -y, so y = -x.
    const right: [number, number][] = [];
    const left: [number, number][] = [];
    const cab: number[] = [];
    let maxTop = 0;
    for (let i = 0; i < SAMPLES; i++) maxTop = Math.max(maxTop, sectionAt(spec, i / (SAMPLES - 1)).top);
    const belt = (top: number) => Math.min(top - 0.09, spec.rotor ? maxTop * 0.5 : maxTop * 0.58);
    for (let i = 0; i < SAMPLES; i++) {
      const t = i / (SAMPLES - 1);
      const s = sectionAt(spec, t);
      const y = -spec.length * (0.5 - t);
      right.push([s.halfWidth, y]);
      left.push([-s.halfWidth, y]);
      cab.push(!single && s.top - belt(s.top) > 0.2 ? 1 : 0);
    }
    const first = cab.indexOf(1);
    const last = cab.lastIndexOf(1);
    let roof = '';
    let screen = '';
    let rear = '';
    if (first >= 0 && last > first) {
      const slice = (a: number, b: number, k: number) => {
        const r: [number, number][] = [];
        const l: [number, number][] = [];
        for (let i = a; i <= b; i++) {
          const s = sectionAt(spec, i / (SAMPLES - 1));
          const w = s.halfWidth * (1 - s.crown) * k;
          r.push([w, right[i]![1]]);
          l.push([-w, left[i]![1]]);
        }
        return `M${pts(r)}L${pts(l.reverse())}Z`;
      };
      const n = last - first;
      roof = slice(first, last, 1);
      screen = slice(first, first + Math.max(2, Math.round(n * 0.22)), 0.96);
      rear = slice(last - Math.max(2, Math.round(n * 0.16)), last, 0.96);
    }
    const tyres = spec.axles.flatMap((a) => {
      const y = -spec.length * (0.5 - a.t);
      const xs = a.halfTrack === 0 ? [0] : [a.halfTrack, -a.halfTrack];
      return xs.map((x) => ({ x: r3(x), y: r3(y), r: a.radius }));
    });
    const nose = right[1]!;
    const tail = right[SAMPLES - 2]!;
    return {
      single,
      outline: `M${pts([...right, ...[...left].reverse()])}Z`,
      roof,
      screen,
      rear,
      tyres,
      lamps: [nose, [-nose[0], nose[1]] as [number, number]],
      tails: [tail, [-tail[0], tail[1]] as [number, number]],
      box: planBox(spec),
    };
  }, [spec]);
  const hub = spec.rotor ? rotorHub(spec.rotor, spec) : null;
  return (
    <svg
      viewBox={g.box.viewBox}
      className={className ? `cw-plan ${className}` : 'cw-plan'}
      data-livery={livery}
      role={title ? 'img' : undefined}
      aria-hidden={title ? undefined : true}
      focusable="false"
      style={{ ['--pw' as string]: g.box.width, ['--ph' as string]: g.box.height }}
    >
      {title ? <title>{title}</title> : null}
      {g.tyres.map((w, i) => (
        <rect key={i} className="pl-tyre" x={r3(w.x - 0.12)} y={r3(w.y - w.r)} width={0.24} height={r3(w.r * 2)} rx={0.05} />
      ))}
      {g.single ? (
        <>
          <path className="pl-body" d={g.outline} />
          <line className="pl-bars" x1={-0.38} y1={r3(g.tyres[0]!.y)} x2={0.38} y2={r3(g.tyres[0]!.y)} />
        </>
      ) : (
        <>
          <path className="pl-body" d={g.outline} />
          {g.roof ? <path className="pl-roof" d={g.roof} /> : null}
          {g.screen ? <path className="pl-glass" d={g.screen} /> : null}
          {g.rear ? <path className="pl-glass" d={g.rear} /> : null}
          <path className="pl-ink" d={g.outline} />
          {g.lamps.map(([x, y], i) => (
            <ellipse key={`l${i}`} className="pl-lamp" cx={r3(x * 0.7)} cy={r3(y + 0.06)} rx={0.13} ry={0.07} />
          ))}
          {g.tails.map(([x, y], i) => (
            <ellipse key={`t${i}`} className="pl-tail" cx={r3(x * 0.72)} cy={r3(y - 0.05)} rx={0.12} ry={0.05} />
          ))}
        </>
      )}
      {hub && spec.rotor ? (
        <g className="pl-rotor">
          <circle cx={0} cy={r3(-hub.x)} r={spec.rotor.radius} />
          <line x1={-spec.rotor.radius} y1={r3(-hub.x)} x2={spec.rotor.radius} y2={r3(-hub.x)} />
          <line x1={0} y1={r3(-hub.x - spec.rotor.radius)} x2={0} y2={r3(-hub.x + spec.rotor.radius)} />
          <circle className="pl-hub" cx={0} cy={r3(-hub.x)} r={0.1} />
        </g>
      ) : null}
    </svg>
  );
}
