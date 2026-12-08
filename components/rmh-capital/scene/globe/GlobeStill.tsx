/**
 * The globe's still: the same picture as GlobeScene, as an SVG orthographic projection centred on the meridian
 * the page faces. The server sends it; phones, reduced motion, Still, no WebGL and low-end devices keep it.
 * Decorative (`aria-hidden`): the office names and their times are the page's own text.
 *
 * The night side needs the time, so it is drawn only when `time` is given (the wrapper gives it after mount, so
 * the server's markup and the first client render agree).
 */
import { useId } from 'react';
import { ARC_FROM, ARC_TO, arcColor } from '../../ui/arc-math';
import {
  DOT_STEP,
  GLOBE_FILL,
  GLOBE_OFFICES,
  GLOBE_TILT,
  PIN_H,
  PIN_LIT,
  dot,
  graticule,
  landDots,
  nightOutline,
  officeRoute,
  pinShows,
  shows,
  sunVector,
  toVec,
  toView,
} from './globe-math';
import type { OfficeId, Vec3 } from './globe-math';

const S = 400;
const C = S / 2;
const R = C * GLOBE_FILL;
const DOT = R * DOT_STEP * (Math.PI / 180) * 0.42;

const r1 = (n: number) => Math.round(n * 10) / 10;
const px = (v: Vec3) => `${r1(C + R * v[0])} ${r1(C - R * v[1])}`;

/** Polylines of [lon, lat] as one path of their visible stretches (front hemisphere only). */
function frontPath(lines: [number, number][][], lon: number, lat: number): string {
  let d = '';
  for (const line of lines) {
    let pen = false;
    for (const [lo, la] of line) {
      const v = toView(toVec(lo, la), lon, lat);
      if (v[2] < 0) {
        pen = false;
        continue;
      }
      d += `${pen ? 'L' : 'M'}${px(v)}`;
      pen = true;
    }
  }
  return d;
}


export interface GlobeStillProps {
  /** The meridian facing the reader, degrees east. */
  lon: number;
  /** The office drawn in signal orange. */
  office?: OfficeId;
  /** Now, in ms since 1970; leave out to draw no night side. */
  time?: number;
  className?: string;
}

export function GlobeStill({ lon, office, time, className = '' }: GlobeStillProps) {
  const uid = useId().replace(/[^a-zA-Z0-9_-]/g, '');
  const clip = `rc-globe-clip-${uid}`;
  const soft = `rc-globe-soft-${uid}`;
  const lat = GLOBE_TILT;
  const grid = graticule(15, 96);
  const gridD = frontPath([...grid.meridians, ...grid.parallels], lon, lat);

  const sun = time !== undefined ? sunVector(new Date(time)) : null;
  // Land dots in four strokes: day or night, and full or faded toward the outline (as the scene fades them).
  const buckets = { day: '', dayEdge: '', night: '', nightEdge: '' };
  for (const [lo, la] of landDots(DOT_STEP)) {
    const w = toVec(lo, la);
    const v = toView(w, lon, lat);
    if (v[2] < 0.08) continue;
    const dark = sun ? dot(w, sun) < 0 : false;
    const edge = v[2] < 0.36;
    const key = dark ? (edge ? 'nightEdge' : 'night') : edge ? 'dayEdge' : 'day';
    buckets[key] += `M${px(v)}h0`;
  }

  let nightD = '';
  if (sun) {
    const pts = nightOutline(toView(sun, lon, lat), 180);
    if (pts.length > 2) nightD = `M${pts.map(([x, y]) => `${r1(C + R * x)} ${r1(C - R * y)}`).join('L')}Z`;
  }

  // The route in short strokes, each inked by its share of the whole length, hidden where it passes behind.
  const route: { d: string; color: string }[] = [];
  for (const leg of officeRoute(64)) {
    const view = leg.points.map((p) => toView(p, lon, lat));
    for (let i = 0; i < view.length - 1; i += 4) {
      let d = '';
      let pen = false;
      for (let k = i; k <= Math.min(i + 4, view.length - 1); k++) {
        const v = view[k]!;
        if (!shows(v)) {
          pen = false;
          continue;
        }
        d += `${pen ? 'L' : 'M'}${px(v)}`;
        pen = true;
      }
      if (d.includes('L')) route.push({ d, color: arcColor(leg.f[i]! * 100, 100, ARC_FROM, ARC_TO) });
    }
  }

  const lit = GLOBE_OFFICES.find((o) => o.id === office);
  const meridianD = lit
    ? frontPath([Array.from({ length: 91 }, (_, i) => [lit.lon, -90 + 2 * i] as [number, number])], lon, lat)
    : '';

  return (
    <svg
      className={`rc-scene-svg rc-globe-still ${className}`.trim()}
      viewBox={`0 0 ${S} ${S}`}
      preserveAspectRatio="xMidYMid meet"
      aria-hidden="true"
      focusable="false"
    >
      <defs>
        <clipPath id={clip}>
          <circle cx={C} cy={C} r={R} />
        </clipPath>
        {/* The terminator is twilight, not a line: the scene shades it over about fifteen degrees. */}
        <filter id={soft} x="-10%" y="-10%" width="120%" height="120%">
          <feGaussianBlur stdDeviation={r1(R * 0.035)} />
        </filter>
      </defs>
      <circle cx={C} cy={C} r={R} className="rc-globe-still-body" />
      {nightD ? (
        <g clipPath={`url(#${clip})`}>
          <path d={nightD} className="rc-globe-still-night" filter={`url(#${soft})`} />
        </g>
      ) : null}
      <path d={gridD} className="rc-globe-still-grid" />
      {meridianD ? <path d={meridianD} className="rc-globe-still-meridian" /> : null}
      <g className="rc-globe-still-land" strokeWidth={r1(DOT)}>
        <path d={buckets.day} className="rc-globe-still-day" />
        <path d={buckets.dayEdge} className="rc-globe-still-day rc-globe-still-edge" />
        <path d={buckets.night} className="rc-globe-still-dark" />
        <path d={buckets.nightEdge} className="rc-globe-still-dark rc-globe-still-edge" />
      </g>
      <circle cx={C} cy={C} r={R} className="rc-globe-still-outline" />
      <g className="rc-globe-still-route">
        {route.map((s, i) => (
          <path key={i} d={s.d} stroke={s.color} />
        ))}
      </g>
      {GLOBE_OFFICES.map((o) => {
        const on = o.id === office;
        const h = on ? PIN_H * PIN_LIT : PIN_H;
        const base = toView(toVec(o.lon, o.lat), lon, lat);
        if (!pinShows(o.lon, o.lat, lon, lat, on)) return null;
        const top = toView(toVec(o.lon, o.lat, 1 + h), lon, lat);
        return (
          <g key={o.id} className={on ? 'rc-globe-still-pin rc-globe-still-pin--on' : 'rc-globe-still-pin'}>
            <path d={`M${px(base)}L${px(top)}`} />
            <circle cx={r1(C + R * top[0])} cy={r1(C - R * top[1])} r={on ? 4.6 : 3.4} />
          </g>
        );
      })}
    </svg>
  );
}
