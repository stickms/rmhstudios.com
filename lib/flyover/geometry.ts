/**
 * Geometry (Sprint 16, feature 02; plan §The ribbon and the camera, REF-F14, REF-F15). Pure maths, no DOM.
 *
 * The world is one sheet bent along its length. Its arc length is the document row `y`. Everything is expressed
 * relative to the focus row (the row under the reader's eye, `cam.focusY`): `a` is the distance along the floor away
 * from the camera, `z` the height above the floor, `φ` the sheet's slope (radians above horizontal, walking away from
 * the camera, so up the page):
 *
 *   φ(d) = progress · max( FOLD · expCurl(u), window(d) ),  d = y − focusY,  u = clamp(−d / (BEND_SPAN · H), 0, 1)
 *
 * The read part of the page (d < 0) lies back into the floor and curls into a wall that faces the camera. The reading
 * window (integration; READ_HALF, READ_TAPER, READ_LIFT_DEG, READ_LEAN_DEG) stands the sheet square to the settled
 * camera from READ_HALF above the focus row down to it, so the post being read is drawn at its natural size (the
 * reading row's line boxes are those of the flat page) whatever its height; below the focus row the part still to come
 * leans back a little, never toward the camera, so nothing below the reading row is magnified past the viewport's
 * edge. Wave 0 had a raised-cosine bump of 34° here and a floor running toward the viewer below it: a rigid plane is
 * posed on the chord between its ends, so a paragraph taller than the bump averaged the lift away (0.55 of its height
 * at the reading row, measured), and the near floor magnified rows to 1.4×.
 *
 * The camera looks at the focus point from `cam.distance` away at `cam.pitch`, with a lens shift that puts the focus
 * row at FOCUS (0.5, phone 0.45) of the viewport height, so at progress 0 (looking straight down, `f = distance`)
 * every row projects onto itself and every matrix is the identity.
 *
 * `planeMatrix` poses one rigid plane tangent to the curve at its anchor's centre. Perspective is folded into each
 * matrix (no ancestor needs `perspective`), the matrix is relative to the element's layout box (`transform-origin:
 * 0 0`), and it is normalised so the origin's homogeneous `w` is 1.
 */
import {
  BEND_SPAN,
  FOCUS,
  FOCUS_PHONE,
  FOLD_DEG,
  FOLD_DEG_PHONE,
  FOV_FLAT,
  FOV_SET,
  NEAR_W,
  PITCH_FLAT,
  PITCH_SET,
  RAISE_DEG,
  READ_HALF,
  READ_LEAN_DEG,
  READ_LIFT_DEG,
  READ_NEAR_SPAN,
  READ_TAPER,
  SHARPNESS,
  SHARPNESS_PHONE,
  CAM_HEIGHT,
} from './constants';
import { easeInOutCubic, expCurl, fade, rise } from './curves';
import type { Camera, DocRect, Geometry, Pose, Projection, Viewport } from './types';

const IDENTITY = 'matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1)';
const DEG = Math.PI / 180;
/** The far plane, px (REF §3.3). */
const FAR = 400000;

export const flatGeometry: Geometry = {
  camera(vp: Viewport, progress: number): Camera {
    return {
      progress,
      rise: rise(progress),
      fade: fade(progress),
      fov: FOV_FLAT,
      pitch: PITCH_FLAT,
      height: CAM_HEIGHT * vp.h,
      distance: vp.h / 2 / Math.tan(((FOV_FLAT / 2) * Math.PI) / 180),
      focusY: vp.scrollY + (vp.phone ? FOCUS_PHONE : FOCUS) * vp.h,
    };
  },
  ribbonAt(y: number): { wy: number; wz: number; angle: number } {
    return { wy: y, wz: 0, angle: 0 };
  },
  project(x: number, y: number, _lift: number, _cam: Camera, vp: Viewport): Projection {
    const vy = y - vp.scrollY;
    return { x, y: vy, depth: 0, scale: 1, visible: vy >= 0 && vy <= vp.h && x >= 0 && x <= vp.w };
  },
  planeMatrix(_rect: DocRect, _pose: Pose, _cam: Camera, _vp: Viewport): string {
    return IDENTITY;
  },
};

// ── The settled camera ──
/**
 * The horizontal scale of the focus row once settled: the page keeps its natural width at the reading row. The
 * reference seats its camera 1.015 H above the floor, which puts the reading row at a scale of 0.60 (a showpiece
 * page, REF §3.3); a feed people read for minutes must stay legible (READ_MIN_SCALE 0.82, both axes; 26: 16 px prose
 * stays 14 px tall at 390, and the line length is unchanged), so the settled distance keeps the focus row at scale 1
 * (it was 0.94 before integration). CAM_HEIGHT is the reference's number and is not used (reported in the plan's
 * deviations).
 */
const FOCUS_SCALE = 1;

const focusFraction = (vp: Viewport): number => (vp.phone ? FOCUS_PHONE : FOCUS);
const focalPx = (fovDeg: number, h: number): number => h / 2 / Math.tan((fovDeg * DEG) / 2);

function cameraFor(vp: Viewport, progress: number): Camera {
  const p = progress < 0 ? 0 : progress > 1 ? 1 : progress;
  const e = easeInOutCubic(p);
  const fov = FOV_FLAT + (FOV_SET - FOV_FLAT) * e;
  const pitch = PITCH_FLAT + (PITCH_SET - PITCH_FLAT) * e;
  const dFlat = focalPx(FOV_FLAT, vp.h);
  const dSet = focalPx(FOV_SET, vp.h) / FOCUS_SCALE;
  const distance = dFlat + (dSet - dFlat) * e;
  return {
    progress: p,
    rise: rise(p),
    fade: fade(p),
    fov,
    pitch,
    height: distance * Math.sin(-pitch * DEG),
    distance,
    focusY: vp.scrollY + focusFraction(vp) * vp.h,
  };
}

// ── The profile: the sheet relative to the focus row, tabulated per (progress, viewport height, phone) ──
const FAR_STEPS = 512;

interface Profile {
  progress: number;
  h: number;
  phone: boolean;
  /** Table step, px. */
  step: number;
  span: number;
  half: number;
  /** The reading window's lie-back above the plateau, px; the lean below the reading row, its run (px) and angle. */
  taper: number;
  nearSpan: number;
  leanRad: number;
  foldRad: number;
  liftRad: number;
  sharp: number;
  nearN: number;
  aFar: Float64Array;
  zFar: Float64Array;
  aNear: Float64Array;
  zNear: Float64Array;
  phiFar: number;
  phiNear: number;
}

const profiles: Profile[] = [];

function slope(d: number, pr: Profile): number {
  // The reading window (integration, sprint 16): square to the camera at and below the reading row, so the row being
  // read is drawn at its natural size whatever its height (a rigid plane is posed on the chord between its ends, and a
  // narrow bump let a tall paragraph's chord average the lift away). Above it the read part lies back over `taper` into
  // the floor and then curls into the wall; below it the part still to come leans back a little (never toward the
  // camera, so nothing is magnified past the viewport's edge).
  let v: number;
  if (d >= 0) {
    const t = d / pr.nearSpan;
    const s = t >= 1 ? 1 : t * t * (3 - 2 * t);
    v = pr.liftRad + pr.leanRad * s;
  } else {
    const a = -d - pr.half;
    v = a <= 0 ? pr.liftRad : a >= pr.taper ? 0 : pr.liftRad * 0.5 * (1 + Math.cos((Math.PI * a) / pr.taper));
    const u = -d / pr.span;
    const wall = pr.foldRad * expCurl(u > 1 ? 1 : u, pr.sharp);
    if (wall > v) v = wall;
  }
  return pr.progress * v;
}

function buildProfile(progress: number, h: number, phone: boolean): Profile {
  const span = BEND_SPAN * h;
  const half = READ_HALF * h;
  const step = span / FAR_STEPS;
  const nearSpan = READ_NEAR_SPAN * h;
  const nearN = Math.ceil(nearSpan / step) + 1;
  const pr: Profile = {
    progress,
    h,
    phone,
    step,
    span,
    half,
    taper: READ_TAPER * h,
    nearSpan,
    leanRad: READ_LEAN_DEG * DEG,
    foldRad: (phone ? FOLD_DEG_PHONE : FOLD_DEG) * DEG,
    liftRad: READ_LIFT_DEG * DEG,
    sharp: phone ? SHARPNESS_PHONE : SHARPNESS,
    nearN,
    aFar: new Float64Array(FAR_STEPS + 1),
    zFar: new Float64Array(FAR_STEPS + 1),
    aNear: new Float64Array(nearN + 1),
    zNear: new Float64Array(nearN + 1),
    phiFar: 0,
    phiNear: 0,
  };
  // Trapezoid integration outward from the focus row; `a` and `z` grow away from the camera.
  let phiPrev = slope(0, pr);
  for (let k = 1; k <= FAR_STEPS; k++) {
    const phi = slope(-k * step, pr);
    pr.aFar[k] = pr.aFar[k - 1]! + ((Math.cos(phi) + Math.cos(phiPrev)) / 2) * step;
    pr.zFar[k] = pr.zFar[k - 1]! + ((Math.sin(phi) + Math.sin(phiPrev)) / 2) * step;
    phiPrev = phi;
    pr.phiFar = phi;
  }
  phiPrev = slope(0, pr);
  for (let k = 1; k <= nearN; k++) {
    const phi = slope(k * step, pr);
    pr.aNear[k] = pr.aNear[k - 1]! - ((Math.cos(phi) + Math.cos(phiPrev)) / 2) * step;
    pr.zNear[k] = pr.zNear[k - 1]! - ((Math.sin(phi) + Math.sin(phiPrev)) / 2) * step;
    phiPrev = phi;
    pr.phiNear = phi;
  }
  return pr;
}

function profileFor(progress: number, h: number, phone: boolean): Profile {
  for (let i = 0; i < profiles.length; i++) {
    const p = profiles[i]!;
    if (p.progress === progress && p.h === h && p.phone === phone) return p;
  }
  const pr = buildProfile(progress, h, phone);
  profiles.unshift(pr);
  if (profiles.length > 4) profiles.pop();
  return pr;
}

/** Sheet position and slope at `d` rows from the focus row, written into `out` (a, z, φ). */
function sheetAt(d: number, pr: Profile, out: Float64Array): void {
  const phi = slope(d, pr);
  let a: number;
  let z: number;
  if (d <= 0) {
    const t = -d / pr.step;
    if (t >= FAR_STEPS) {
      const rest = -d - pr.span;
      a = pr.aFar[FAR_STEPS]! + rest * Math.cos(pr.phiFar);
      z = pr.zFar[FAR_STEPS]! + rest * Math.sin(pr.phiFar);
    } else {
      const i = Math.floor(t);
      const f = t - i;
      a = pr.aFar[i]! + (pr.aFar[i + 1]! - pr.aFar[i]!) * f;
      z = pr.zFar[i]! + (pr.zFar[i + 1]! - pr.zFar[i]!) * f;
    }
  } else {
    const t = d / pr.step;
    if (t >= pr.nearN) {
      const rest = d - pr.nearN * pr.step;
      a = pr.aNear[pr.nearN]! - rest * Math.cos(pr.phiNear);
      z = pr.zNear[pr.nearN]! - rest * Math.sin(pr.phiNear);
    } else {
      const i = Math.floor(t);
      const f = t - i;
      a = pr.aNear[i]! + (pr.aNear[i + 1]! - pr.aNear[i]!) * f;
      z = pr.zNear[i]! + (pr.zNear[i + 1]! - pr.zNear[i]!) * f;
    }
  }
  out[0] = a;
  out[1] = z;
  out[2] = phi;
}

// ── The camera frame ──
interface Lens {
  f: number;
  cx: number;
  cy: number;
  cp: number;
  sp: number;
  /** The camera's position relative to the focus point (a, z). */
  ac: number;
  zc: number;
}

function lensFor(cam: Camera, vp: Viewport): Lens {
  const pitch = -cam.pitch * DEG;
  const cp = Math.cos(pitch);
  const sp = Math.sin(pitch);
  return {
    f: focalPx(cam.fov, vp.h),
    cx: vp.w / 2,
    cy: focusFraction(vp) * vp.h,
    cp,
    sp,
    ac: -cam.distance * cp,
    zc: cam.distance * sp,
  };
}

const scratchSheet = new Float64Array(3);

/** Which side of the viewport a document x is on, as a margin helper (RTL swaps the sides). */
export function sideOf(x: number, vp: Viewport): 'start' | 'end' {
  const left = x < vp.w / 2;
  return left !== vp.rtl ? 'start' : 'end';
}

// ── planeMatrix ──
/** One plane's homogeneous map, for the four corners and the children: 16 numbers, column-major, and its status. */
export interface PlaneMap {
  m: Float64Array;
  /** False when a corner is at w ≤ NEAR_W or the whole plane lies more than one viewport below the bottom edge. */
  onStage: boolean;
  /** Corner w values (top-left, top-right, bottom-left, bottom-right) before normalisation. */
  w: Float64Array;
  /**
   * The same map as a list of transform functions, for keyframes (see `mapToList`): the screen offset (x, y), the
   * origin in camera space (x, y, z), the rotation about x and about z (rad), the shortening along the row, the focal
   * length. Valid for a pose without raise.
   */
  list: Float64Array;
}

export function makePlaneMap(): PlaneMap {
  return { m: new Float64Array(16), onStage: true, w: new Float64Array(4), list: new Float64Array(9) };
}

const W3 = new Float64Array(12);

/**
 * Computes the plane's matrix into `out` (column-major as CSS reads it, perspective folded in, `w` of the origin = 1)
 * and its on-stage status. `raise` overrides `pose.raise` (the drivers composite it separately). No allocation.
 */
export function planeMapInto(
  out: PlaneMap,
  rect: DocRect,
  pose: Pose,
  raise: number,
  cam: Camera,
  vp: Viewport,
): PlaneMap {
  const profile = profileFor(cam.progress, vp.h, vp.phone);
  const lens = lensFor(cam, vp);
  const { w, h } = rect;
  // The plane's frame is the chord between the sheet's points at the rect's top and bottom edges: the plane's ends lie
  // exactly on the sheet, so two rows that share an edge in the document share it on the screen (no gap, no overlap),
  // and a row is never lifted off the sheet at its ends. The chord is shorter than the arc by about κ²h³/24, so the
  // plane is shortened by that ratio along its height (under 0.2 % for a row of 0.3 H).
  sheetAt(rect.y - cam.focusY, profile, scratchSheet);
  const aTop = scratchSheet[0]!;
  const zTop = scratchSheet[1]!;
  sheetAt(rect.y + h - cam.focusY, profile, scratchSheet);
  const dA = aTop - scratchSheet[0]!;
  const dZ = zTop - scratchSheet[1]!;
  const chord = Math.hypot(dA, dZ);
  const ac = (aTop + scratchSheet[0]!) / 2;
  const zc = (zTop + scratchSheet[1]!) / 2;
  const cphi = chord > 0 ? dA / chord : 1;
  const sphi = chord > 0 ? dZ / chord : 0;
  const shrink = h > 0 && chord > 0 ? chord / h : 1;
  const rho = raise * RAISE_DEG * DEG;
  const cr = Math.cos(rho);
  const sr = Math.sin(rho);
  const cy = Math.cos(pose.yaw);
  const sy = Math.sin(pose.yaw);
  const cs = Math.cos(pose.stand);
  const ss = Math.sin(pose.stand);
  const half = h / 2;
  const halfS = half * shrink;
  const centreX = rect.x + w / 2 - lens.cx;
  // Four points: the origin (local 0,0,0) and one unit along each local axis, pushed through
  // raise → yaw → stand → lift → the sheet frame → the camera frame. The pipeline is affine, so differences are columns.
  for (let i = 0; i < 4; i++) {
    const lx = i === 1 ? 1 : 0;
    const ly = i === 2 ? 1 : 0;
    const lz = i === 3 ? 1 : 0;
    const p = lx - w / 2;
    const q = half - ly;
    const v0 = q + half;
    const q1 = (v0 * cr - lz * sr - half) * shrink;
    const r1 = v0 * sr + lz * cr;
    const p2 = p * cy - q1 * sy;
    const q2 = p * sy + q1 * cy;
    const v1 = q2 + halfS;
    const q3 = v1 * cs - r1 * ss - halfS;
    const r3 = v1 * ss + r1 * cs + pose.lift;
    const X = centreX + p2;
    const A = ac + q3 * cphi - r3 * sphi;
    const Z = zc + q3 * sphi + r3 * cphi;
    const cA = A - lens.ac;
    const cZ = Z - lens.zc;
    W3[i * 3] = X;
    W3[i * 3 + 1] = cA * lens.sp + cZ * lens.cp; // up
    W3[i * 3 + 2] = cA * lens.cp - cZ * lens.sp; // depth
  }
  const depthO = W3[2]!;
  const m = out.m;
  const ww = out.w;
  out.onStage = false;
  if (!(depthO > NEAR_W)) {
    ww[0] = ww[1] = ww[2] = ww[3] = 0;
    return out;
  }
  const scale = 1 / depthO;
  const lst = out.list;
  lst[0] = lens.cx - rect.x;
  lst[1] = lens.cy - (rect.y - vp.scrollY);
  lst[2] = W3[0]!;
  lst[3] = -W3[1]!;
  lst[4] = lens.f - depthO;
  lst[5] = Math.PI / 2 - Math.atan2(sphi, cphi) - Math.atan2(lens.sp, lens.cp) - pose.stand;
  lst[6] = -pose.yaw;
  lst[7] = shrink;
  lst[8] = lens.f;
  const Lx = rect.x;
  const Ly = rect.y - vp.scrollY;
  // Columns 1-3: the image of each local axis (differences); column 4: the origin. x' and y' are taken relative to
  // the layout box (the box is at (Lx, Ly) in the viewport and CSS adds that after the transform).
  for (let c = 0; c < 4; c++) {
    const o = c === 3 ? 0 : (c + 1) * 3;
    const hor = c === 3 ? W3[0]! : W3[o]! - W3[0]!;
    const up = c === 3 ? W3[1]! : W3[o + 1]! - W3[1]!;
    const dep = c === 3 ? depthO : W3[o + 2]! - depthO;
    m[c * 4] = (lens.cx * dep + lens.f * hor - Lx * dep) * scale;
    m[c * 4 + 1] = (lens.cy * dep - lens.f * up - Ly * dep) * scale;
    m[c * 4 + 2] = c === 3 ? 0 : -dep * scale;
    m[c * 4 + 3] = dep * scale;
  }
  // Corners (top-left, top-right, bottom-left, bottom-right): w, and the lowest screen y for the off-stage rule.
  let stage = true;
  let lowest = Infinity;
  for (let k = 0; k < 4; k++) {
    const lx = k & 1 ? w : 0;
    const ly = k & 2 ? h : 0;
    const wk = m[3]! * lx + m[7]! * ly + m[15]!;
    ww[k] = wk;
    if (!(wk > NEAR_W)) stage = false;
    else {
      const yy = (m[1]! * lx + m[5]! * ly + m[13]!) / wk + Ly;
      if (yy < lowest) lowest = yy;
    }
  }
  if (stage && lowest > 2 * vp.h) stage = false;
  out.onStage = stage;
  return out;
}

// ── Formatting ──
/** At most six significant digits, no exponent for ordinary values, and -0 / dust written as 0. */
const POW10 = [1, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10];
function fmt6(v: number): string {
  const a = v < 0 ? -v : v;
  if (a < 1e-9) return '0';
  if (a >= 1e6) return String(Math.round(v));
  // Decimals that leave six significant digits: 5 - floor(log10(a)), by comparison (this runs 16 times per matrix).
  let dec: number;
  if (a >= 1e5) dec = 0;
  else if (a >= 1e4) dec = 1;
  else if (a >= 1e3) dec = 2;
  else if (a >= 100) dec = 3;
  else if (a >= 10) dec = 4;
  else if (a >= 1) dec = 5;
  else dec = 5 - Math.floor(Math.log10(a));
  if (dec > 15) return '0';
  const k = dec <= 10 ? POW10[dec]! : Math.pow(10, dec);
  const r = Math.round(v * k) / k;
  return r === 0 ? '0' : String(r);
}

function matrixString(m: Float64Array): string {
  return (
    'matrix3d(' +
    fmt6(m[0]!) +
    ',' +
    fmt6(m[1]!) +
    ',' +
    fmt6(m[2]!) +
    ',' +
    fmt6(m[3]!) +
    ',' +
    fmt6(m[4]!) +
    ',' +
    fmt6(m[5]!) +
    ',' +
    fmt6(m[6]!) +
    ',' +
    fmt6(m[7]!) +
    ',' +
    fmt6(m[8]!) +
    ',' +
    fmt6(m[9]!) +
    ',' +
    fmt6(m[10]!) +
    ',' +
    fmt6(m[11]!) +
    ',' +
    fmt6(m[12]!) +
    ',' +
    fmt6(m[13]!) +
    ',' +
    fmt6(m[14]!) +
    ',' +
    fmt6(m[15]!) +
    ')'
  );
}

/**
 * The off-stage pose (V-1): a pure 2D translation that puts the box's top edge two viewport heights below the
 * viewport's top, that is one viewport height below its bottom edge. It stays in the tree and keeps its tab stop.
 */
export function offStageMatrix(rect: DocRect, vp: Viewport): string {
  const ty = 2 * vp.h - (rect.y - vp.scrollY);
  return 'matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,0,' + fmt6(ty) + ',0,1)';
}

/**
 * The map as a transform list: `translate3d(sx, sy, 0) perspective(f) translate3d(ox, oy, oz) rotateX(a) rotateZ(g)
 * scale3d(1, s, 1)`. It is the same map as the matrix. Keyframes use it because a browser interpolates a pair of
 * lists function by function (smooth in the pose's own parameters), where a pair of matrices is interpolated by
 * decomposition, which for these matrices (a perspective far from the element's origin) is not close to the screen
 * positions in between. Raise is not in it (the drivers composite that separately); off stage it is the translation.
 */
export function mapToList(map: PlaneMap, rect: DocRect, vp: Viewport): string {
  if (!map.onStage) return offStageMatrix(rect, vp);
  const l = map.list;
  return (
    'translate3d(' +
    fmt6(l[0]!) +
    'px,' +
    fmt6(l[1]!) +
    'px,0) perspective(' +
    fmt6(l[8]!) +
    'px) translate3d(' +
    fmt6(l[2]!) +
    'px,' +
    fmt6(l[3]!) +
    'px,' +
    fmt6(l[4]!) +
    'px) rotateX(' +
    fmt6(l[5]!) +
    'rad) rotateZ(' +
    fmt6(l[6]!) +
    'rad) scale3d(1,' +
    fmt6(l[7]!) +
    ',1)'
  );
}

/** The written form of a computed map: its matrix, or the off-stage translation. */
export function mapToString(map: PlaneMap, rect: DocRect, vp: Viewport): string {
  return map.onStage ? matrixString(map.m) : offStageMatrix(rect, vp);
}

const scratchMap = makePlaneMap();

/** True when the pose is all zeros (a lying, unlifted, unraised plane). */
const isRest = (p: Pose, raise: number): boolean => p.lift === 0 && p.stand === 0 && p.yaw === 0 && raise === 0;

/**
 * The CSS matrix for a plane (no raise composition: `raise` is the pose's own). At progress 0 with a resting pose it is
 * the identity, exactly (the flat page, pixel for pixel).
 */
export function planeMatrixString(rect: DocRect, pose: Pose, raise: number, cam: Camera, vp: Viewport): string {
  if (cam.progress <= 0 && isRest(pose, raise)) return IDENTITY;
  return mapToString(planeMapInto(scratchMap, rect, pose, raise, cam, vp), rect, vp);
}

/**
 * Where the four corners of a `w × h` plane land (offsets from its layout box, viewport px) for a transform list's
 * parameters: what a browser draws for a list it has interpolated function by function. Written into `out` (8 numbers,
 * top-left, top-right, bottom-left, bottom-right).
 */
export function listCorners(l: ArrayLike<number>, w: number, h: number, out: Float64Array): void {
  const ca = Math.cos(l[5]!);
  const sa = Math.sin(l[5]!);
  const cg = Math.cos(l[6]!);
  const sg = Math.sin(l[6]!);
  for (let k = 0; k < 4; k++) {
    const lx = k & 1 ? w : 0;
    const ly = (k & 2 ? h : 0) * l[7]!;
    const x1 = lx * cg - ly * sg;
    const y1 = lx * sg + ly * cg;
    const X = x1 + l[2]!;
    const Y = y1 * ca + l[3]!;
    const Z = y1 * sa + l[4]!;
    const wk = 1 - Z / l[8]!;
    out[k * 2] = l[0]! + X / wk;
    out[k * 2 + 1] = l[1]! + Y / wk;
  }
}

/** The plane's transform list (see `mapToList`), without raise. */
export function planeListString(rect: DocRect, pose: Pose, cam: Camera, vp: Viewport): string {
  return mapToList(planeMapInto(scratchMap, rect, pose, 0, cam, vp), rect, vp);
}

/** The local matrix the raise composites on top of a plane's base matrix (a rotation about its base edge). */
export function raiseLocalMatrix(raise: number, h: number): string {
  const rho = raise * RAISE_DEG * DEG;
  return 'translate3d(0,' + fmt6(h) + 'px,0) rotateX(' + fmt6(-rho) + 'rad) translate3d(0,' + fmt6(-h) + 'px,0)';
}

// ── The Geometry the engine uses ──
export const ribbonGeometry: Geometry = {
  camera: cameraFor,

  ribbonAt(y: number, cam: Camera, vp: Viewport): { wy: number; wz: number; angle: number } {
    const pr = profileFor(cam.progress, vp.h, vp.phone);
    sheetAt(y - cam.focusY, pr, scratchSheet);
    return { wy: cam.focusY - scratchSheet[0]!, wz: scratchSheet[1]!, angle: scratchSheet[2]! };
  },

  project(x: number, y: number, lift: number, cam: Camera, vp: Viewport): Projection {
    const pr = profileFor(cam.progress, vp.h, vp.phone);
    const lens = lensFor(cam, vp);
    sheetAt(y - cam.focusY, pr, scratchSheet);
    const phi = scratchSheet[2]!;
    const A = scratchSheet[0]! - lift * Math.sin(phi);
    const Z = scratchSheet[1]! + lift * Math.cos(phi);
    const dA = A - lens.ac;
    const dZ = Z - lens.zc;
    const up = dA * lens.sp + dZ * lens.cp;
    const depth = dA * lens.cp - dZ * lens.sp;
    if (!(depth > NEAR_W)) return { x: lens.cx, y: lens.cy, depth, scale: 0, visible: false };
    const scale = lens.f / depth;
    return {
      x: lens.cx + (x - lens.cx) * scale,
      y: lens.cy - up * scale,
      depth,
      scale,
      visible: depth < FAR,
    };
  },

  planeMatrix(rect: DocRect, pose: Pose, cam: Camera, vp: Viewport): string {
    return planeMatrixString(rect, pose, pose.raise, cam, vp);
  },
};

/** The geometry the engine uses. */
export const geometry: Geometry = ribbonGeometry;
