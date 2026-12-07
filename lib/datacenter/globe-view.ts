/**
 * The index page's night-side globe, as arithmetic: where the camera is at each stop, and where a campus lands on
 * screen from it. Nothing here imports three.js, React or the DOM. The WebGL effect, the still poster's SVG pins and
 * the tests all read the same numbers, so the poster is a picture of the same view the shader draws.
 *
 * The camera looks at the centre of a unit sphere from `dist` radii away, over a point (lon, lat), with +Y up.
 */
import { CAMPUSES, type Campus } from './campuses';
import { CAMPUS_COORDS } from './network';

export const GLOBE_FOV_DEG = 35;

export type Vec3 = [number, number, number];

/** How far the picture is moved, as a fraction of the viewport width (x, to the right) and height (y, up). */
export interface Seat {
  x: number;
  y: number;
}

/** A wide viewport seats the globe beside the caption (inline-end); a tall one lifts it above the caption. */
export function seatFor(aspect: number): Seat {
  return aspect >= 1.2 ? { x: 0.17, y: 0 } : { x: 0, y: 0.2 };
}

/** A tall viewport backs the camera off so the globe is not wider than the screen. */
export function scaledDist(dist: number, aspect: number): number {
  return aspect >= 1.2 ? dist : dist * Math.min(1.9, Math.max(1, (1.2 / aspect) * 0.62));
}

export interface GlobeView {
  lon: number;
  lat: number;
  /** Camera distance from the centre, in sphere radii. */
  dist: number;
}

/** Unit vector for a longitude and latitude in degrees (x toward lon 0 / lat 0 is +Z, +Y is north). */
export function lonLatToVec(lon: number, lat: number): Vec3 {
  const lo = (lon * Math.PI) / 180;
  const la = (lat * Math.PI) / 180;
  const c = Math.cos(la);
  return [c * Math.sin(lo), Math.sin(la), c * Math.cos(lo)];
}

const dot = (a: Vec3, b: Vec3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: Vec3, b: Vec3): Vec3 => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const norm = (a: Vec3): Vec3 => {
  const l = Math.hypot(a[0], a[1], a[2]) || 1;
  return [a[0] / l, a[1] / l, a[2] / l];
};

/**
 * A point on the sphere in normalised device coordinates (x right, y up, both -1..1) seen from `view`, or null when
 * it is on the far side. `seat` moves the whole picture by that fraction of the viewport (see {@link seatFor}).
 */
export function project(
  lon: number,
  lat: number,
  view: GlobeView,
  aspect: number,
  seat: Seat = { x: 0, y: 0 },
): { x: number; y: number } | null {
  const v = lonLatToVec(lon, lat);
  const dir = lonLatToVec(view.lon, view.lat);
  const dist = scaledDist(view.dist, aspect);
  const eye: Vec3 = [dir[0] * dist, dir[1] * dist, dir[2] * dist];
  // On the near hemisphere only: the tangent plane at v must face the eye.
  if (dot(v, eye) <= 1) return null;
  const f: Vec3 = [-dir[0], -dir[1], -dir[2]];
  const r = norm(cross(f, [0, 1, 0]));
  const u = cross(r, f);
  const rel: Vec3 = [v[0] - eye[0], v[1] - eye[1], v[2] - eye[2]];
  const z = dot(rel, f);
  const tan = Math.tan((GLOBE_FOV_DEG * Math.PI) / 360);
  return { x: dot(rel, r) / (z * tan * aspect) + seat.x * 2, y: dot(rel, u) / (z * tan) + seat.y * 2 };
}

/** Percent of the poster's width and height (origin top-start) for a campus, or null when it is not in view. */
export function posterPoint(code: string, view: GlobeView, aspect: number): { x: number; y: number } | null {
  const c = CAMPUS_COORDS[code];
  if (!c) return null;
  const p = project(c.lon, c.lat, view, aspect, seatFor(aspect));
  if (!p || Math.abs(p.x) > 1 || Math.abs(p.y) > 1) return null;
  return { x: Math.round((50 + p.x * 50) * 100) / 100, y: Math.round((50 - p.y * 50) * 100) / 100 };
}

/** Angular radius of a campus's ring on the globe, radians: grows with the square root of its megawatts. */
export function ringRadius(megawatts: number): number {
  return 0.016 + 0.0052 * Math.sqrt(megawatts);
}

/** The view for the orbit stop (the whole estate's side of the planet) and the poster. */
export const ORBIT_VIEW: GlobeView = { lon: -38, lat: 26, dist: 4.2 };

export type StageKind = 'orbit' | 'campus' | 'story';

export interface Stage {
  id: string;
  kind: StageKind;
  /** The campus a campus stop is on; a story stop stays over the campus before it. */
  campus: Campus | null;
  view: GlobeView;
}

/**
 * The descent, in order. The campuses go in the order of their megawatts (Ashburn first), and a story stop pulls the
 * camera back a little over the campus before it, so the copy between two stops is read at altitude.
 */
const ORDER = ['ash-01', 'dub-02', 'fra-03', 'sin-01', 'pdx-01', 'gru-01'] as const;
const STORY_AFTER: Record<string, string> = {
  'ash-01': 'floor',
  'dub-02': 'power',
  'fra-03': 'cooling',
  'sin-01': 'network',
};

export function buildStages(): Stage[] {
  const out: Stage[] = [{ id: 'orbit', kind: 'orbit', campus: null, view: ORBIT_VIEW }];
  for (const id of ORDER) {
    const campus = CAMPUSES.find((c) => c.id === id)!;
    const at = CAMPUS_COORDS[campus.code]!;
    out.push({ id, kind: 'campus', campus, view: { lon: at.lon, lat: Math.min(62, at.lat + 6), dist: 1.95 } });
    const story = STORY_AFTER[id];
    if (story) {
      out.push({
        id: `story-${story}`,
        kind: 'story',
        campus,
        view: { lon: at.lon, lat: Math.min(62, at.lat + 8), dist: 2.7 },
      });
    }
  }
  return out;
}

/** Camera distance as a printed altitude, in kilometres above the surface (Earth's mean radius 6371 km). */
export function altitudeKm(dist: number): number {
  return Math.round(((dist - 1) * 6371) / 10) * 10;
}

const smooth = (t: number) => t * t * (3 - 2 * t);

/** The camera at a fractional stage index: a smoothstep between the two stops either side, on the sphere. */
export function viewAt(stages: Stage[], s: number): GlobeView {
  const clamped = Math.max(0, Math.min(stages.length - 1, s));
  const i = Math.min(stages.length - 2, Math.floor(clamped));
  const t = smooth(clamped - i);
  const a = stages[i]!.view;
  const b = stages[i + 1]!.view;
  const va = lonLatToVec(a.lon, a.lat);
  const vb = lonLatToVec(b.lon, b.lat);
  const m = norm([va[0] + (vb[0] - va[0]) * t, va[1] + (vb[1] - va[1]) * t, va[2] + (vb[2] - va[2]) * t]);
  return {
    lon: (Math.atan2(m[0], m[2]) * 180) / Math.PI,
    lat: (Math.asin(Math.max(-1, Math.min(1, m[1]))) * 180) / Math.PI,
    dist: a.dist + (b.dist - a.dist) * t,
  };
}
