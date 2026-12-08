/**
 * A body of the Mews drawn the way a coachbuilder's draughtsman would: side elevation in fine ink line with a livery
 * wash, at true scale (1 SVG unit = 1 metre).
 *
 * Everything is derived from the same sections the 3D hull is lofted from (`sectionAt`, `wheelCentres`), so a roofline
 * edited in `lib/rideshare/cars.ts` moves here too. The line-work is the coachbuilder's: the belt line, the glasshouse
 * with its pillars, door cut-lines, a gilt coachline, the wheel arches and wire wheels, a ground shadow. Colours are
 * not in this file: `data-livery` on the svg picks a group of `--cw-*` variables from rmh-cars.css, so the same drawing
 * serves the doors of the yard, and (rotated) the cab rank.
 *
 * Size it with `--cw-m` (pixels per metre) on any ancestor, or `width`: the viewBox is exactly the body's box plus a
 * hand's breadth, so two bodies drawn with the same `--cw-m` stand in true relative scale (the bike is a third of the
 * helicopter).
 */
import { useMemo } from 'react';
import { sectionAt, wheelCentres } from '@/lib/rideshare/car-hull';
import type { CarBodySpec } from '@/lib/rideshare/cars';
import { rotorHub } from '@/lib/rideshare/car-hull';

const SAMPLES = 48;
const PAD = 0.12;

/** Rounded so the server's and the browser's arithmetic print the same digits (no hydration mismatch). */
const r3 = (n: number) => Math.round(n * 1000) / 1000;
const pts = (a: [number, number][]) => a.map(([x, y]) => `${r3(x)},${r3(y)}`).join('L');

export interface CoachworkGeometry {
  viewBox: string;
  /** The drawing's width and height in metres. */
  width: number;
  height: number;
}

/** The viewBox a body is drawn in, for pages that size it in metres. */
export function coachworkBox(spec: CarBodySpec): CoachworkGeometry {
  let x0 = -spec.length / 2;
  let x1 = spec.length / 2;
  let top = 0;
  for (let i = 0; i <= 12; i++) top = Math.max(top, sectionAt(spec, i / 12).top);
  if (spec.rotor) {
    const hub = rotorHub(spec.rotor, spec);
    x0 = Math.min(x0, hub.x - spec.rotor.radius);
    x1 = Math.max(x1, hub.x + spec.rotor.radius);
    top = Math.max(top, spec.rotor.y);
  }
  const width = r3(x1 - x0 + PAD * 2);
  const height = r3(top + PAD * 1.5);
  return { viewBox: `${r3(x0 - PAD)} ${r3(-top - PAD)} ${width} ${height}`, width, height };
}

export function Coachwork({
  spec,
  livery,
  title,
  className,
}: {
  spec: CarBodySpec;
  /** The livery group in rmh-cars.css: `x`, `comfort`, `black`, `green`, `xl`, `bike`, `heli`. */
  livery: string;
  title?: string;
  className?: string;
}) {
  const g = useMemo(() => {
    const single = spec.axles.some((a) => a.halfTrack === 0);
    const crown: [number, number][] = [];
    const floor: [number, number][] = [];
    const tops: number[] = [];
    for (let i = 0; i < SAMPLES; i++) {
      const t = i / (SAMPLES - 1);
      const s = sectionAt(spec, t);
      const x = spec.length * (0.5 - t);
      crown.push([x, -s.top]);
      floor.push([x, -s.floor]);
      tops.push(s.top);
    }
    const maxTop = Math.max(...tops);
    // The belt line: the waist of the body, a fixed share of its tallest point, never above the crown.
    const beltH = (i: number) => Math.min(tops[i]! - 0.09, spec.rotor ? maxTop * 0.5 : maxTop * 0.58);
    const belt: [number, number][] = crown.map(([x], i) => [x, -beltH(i)]);
    const sill: [number, number][] = floor.map(([x, y], i) => [x, y - Math.min(0.2, (tops[i]! - -y) * 0.3)]);
    // Glasshouse: where the crown stands clear of the belt. Cars and the pod only; a bicycle has none.
    const lit = crown.map((_, i) => tops[i]! - beltH(i) > 0.2);
    const first = single ? -1 : lit.indexOf(true);
    const last = single ? -1 : lit.lastIndexOf(true);
    let glass: [number, number][] = [];
    const pillars: [number, number, number][] = [];
    if (first >= 0 && last > first) {
      const up: [number, number][] = [];
      const dn: [number, number][] = [];
      for (let i = first; i <= last; i++) {
        up.push([crown[i]![0], crown[i]![1] + 0.07]);
        dn.push([belt[i]![0], belt[i]![1] - 0.02]);
      }
      glass = [...up, ...dn.reverse()];
      // The A pillar, one or two B pillars and the C pillar, from the belt to the roof.
      const n = last - first;
      const marks = spec.rotor ? [0.5] : spec.id === 'RMH_XL' ? [0.3, 0.55, 0.8] : [0.46];
      for (const m of marks) {
        const i = first + Math.round(n * m);
        pillars.push([crown[i]![0], crown[i]![1] + 0.07, belt[i]![1]]);
      }
    }
    // Door cut-lines run from the belt to the sill at the pillars.
    const cuts = pillars.map(([x, , b]) => {
      const i = Math.round(crown.findIndex(([cx]) => Math.abs(cx - x) < 1e-6));
      return [x, b, floor[Math.max(0, i)]![1] - 0.03] as [number, number, number];
    });
    // A coachline a hand below the belt (gilt), and a second for the Black's double lining.
    const line = belt.map(([x, y]) => [x, y + 0.14] as [number, number]);
    const line2 = belt.map(([x, y]) => [x, y + 0.2] as [number, number]);
    // A lamp at the nose, a lamp at the tail.
    const noseI = 2;
    const lamp: [number, number] = [crown[noseI]![0] - 0.02, (crown[noseI]![1] + floor[noseI]![1]) / 2 - 0.02];
    return {
      single,
      outline: `M${pts([...crown, ...[...floor].reverse()])}Z`,
      roofPath: first >= 0 ? `M${pts(crown.slice(first, last + 1))}L${pts([...belt.slice(first, last + 1)].reverse())}Z` : '',
      sillPath: `M${pts(floor)}L${pts([...sill].reverse())}Z`,
      beltPath: `M${pts(belt)}`,
      linePath: `M${pts(line)}`,
      line2Path: `M${pts(line2)}`,
      glassPath: glass.length ? `M${pts(glass)}Z` : '',
      pillars,
      cuts,
      lamp,
      wheels: wheelCentres(spec)
        .filter((w) => w.z >= 0)
        .map((w) => ({ cx: r3(w.x), cy: r3(-w.y), r: spec.axles.find((a) => Math.abs(spec.length * (0.5 - a.t) - w.x) < 1e-6)!.radius })),
      box: coachworkBox(spec),
    };
  }, [spec]);

  const rotor = spec.rotor ? rotorHub(spec.rotor, spec) : null;
  const clip = `cw-clip-${livery}`;
  return (
    <svg
      viewBox={g.box.viewBox}
      className={className}
      data-livery={livery}
      role={title ? 'img' : undefined}
      aria-hidden={title ? undefined : true}
      focusable="false"
      style={{ ['--cw-w' as string]: g.box.width, ['--cw-h' as string]: g.box.height }}
    >
      {title ? <title>{title}</title> : null}
      <defs>
        <clipPath id={clip}>
          <path d={g.outline} />
        </clipPath>
      </defs>
      {/* ground shadow */}
      <ellipse className="cw-shadow" cx={0} cy={0.02} rx={spec.length * 0.46} ry={0.07} />
      {g.single ? (
        <Bicycle g={g} />
      ) : (
        <>
          <path className="cw-body" d={g.outline} />
          {g.roofPath ? <path className="cw-roof" d={g.roofPath} clipPath={`url(#${clip})`} /> : null}
          <path className="cw-sill" d={g.sillPath} clipPath={`url(#${clip})`} />
          {g.glassPath ? <path className="cw-glass" d={g.glassPath} /> : null}
          {/* wheel arches cut into the body */}
          <g clipPath={`url(#${clip})`}>
            {g.wheels.map((w, i) => (
              <circle key={i} className="cw-arch" cx={w.cx} cy={w.cy} r={r3(w.r * 1.2)} />
            ))}
          </g>
          <path className="cw-line cw-coachline" d={g.linePath} clipPath={`url(#${clip})`} />
          {livery === 'black' ? <path className="cw-line cw-coachline" d={g.line2Path} clipPath={`url(#${clip})`} /> : null}
          <path className="cw-ink cw-belt" d={g.beltPath} clipPath={`url(#${clip})`} />
          {g.pillars.map(([x, y0, y1], i) => (
            <line key={`p${i}`} className="cw-ink" x1={r3(x)} y1={r3(y0)} x2={r3(x)} y2={r3(y1)} />
          ))}
          {g.cuts.map(([x, y0, y1], i) => (
            <line key={`c${i}`} className="cw-ink cw-cut" x1={r3(x)} y1={r3(y0)} x2={r3(x)} y2={r3(y1)} />
          ))}
          <circle className="cw-lamp" cx={r3(g.lamp[0])} cy={r3(g.lamp[1])} r={0.075} />
          <path className="cw-ink cw-outline" d={g.outline} />
          {rotor && spec.rotor ? <Rotor spec={spec} /> : null}
        </>
      )}
      {g.wheels.map((w, i) => (
        <Wheel key={i} cx={w.cx} cy={w.cy} r={w.r} wire={g.single} />
      ))}
    </svg>
  );
}

function Wheel({ cx, cy, r, wire }: { cx: number; cy: number; r: number; wire: boolean }) {
  const n = wire ? 20 : 12;
  const spokes: [number, number, number, number][] = [];
  for (let k = 0; k < n; k++) {
    const a = (k * Math.PI * 2) / n;
    spokes.push([r3(Math.cos(a) * r * 0.12), r3(Math.sin(a) * r * 0.12), r3(Math.cos(a) * r * (wire ? 0.9 : 0.66)), r3(Math.sin(a) * r * (wire ? 0.9 : 0.66))]);
  }
  return (
    <g transform={`translate(${cx} ${cy})`}>
      <circle className="cw-tyre" r={r} />
      <circle className="cw-rim" r={r3(r * (wire ? 0.9 : 0.66))} />
      {spokes.map((s, k) => (
        <line key={k} className="cw-spoke" x1={s[0]} y1={s[1]} x2={s[2]} y2={s[3]} />
      ))}
      <circle className="cw-hub" r={r3(r * 0.13)} />
    </g>
  );
}

function Rotor({ spec }: { spec: CarBodySpec }) {
  const hub = rotorHub(spec.rotor!, spec);
  const top = sectionAt(spec, spec.rotor!.t).top;
  return (
    <g className="cw-ink cw-rotor">
      <line x1={r3(hub.x)} y1={r3(-top)} x2={r3(hub.x)} y2={r3(-hub.y)} />
      <line className="cw-blade" x1={r3(hub.x - spec.rotor!.radius)} y1={r3(-hub.y)} x2={r3(hub.x + spec.rotor!.radius)} y2={r3(-hub.y)} />
      <circle className="cw-hub" cx={r3(hub.x)} cy={r3(-hub.y)} r={0.07} />
    </g>
  );
}

/** The bicycle: its one outline is the frame and saddle; the mudguards arch over each wheel. */
function Bicycle({ g }: { g: { outline: string; wheels: { cx: number; cy: number; r: number }[] } }) {
  return (
    <>
      <path className="cw-body" d={g.outline} />
      <path className="cw-ink cw-outline" d={g.outline} />
      {g.wheels.map((w, i) => {
        const r = r3(w.r * 1.12);
        return <path key={i} className="cw-guard" d={`M${r3(w.cx - r)} ${w.cy}A${r} ${r} 0 0 1 ${r3(w.cx + r)} ${w.cy}`} />;
      })}
    </>
  );
}
