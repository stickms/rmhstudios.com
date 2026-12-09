// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { Globe } from '../scene/globe/Globe';
import { GlobeStill } from '../scene/globe/GlobeStill';
import {
  GLOBE_FILL,
  GLOBE_OFFICES,
  GLOBE_TILT,
  PIN_H,
  RIM,
  arcLift,
  dot,
  drawEase,
  faceAt,
  faceAtIndex,
  facing,
  fitDistance,
  greatArc,
  isLand,
  isNight,
  landDots,
  limbCircle,
  nearestTurn,
  nightOutline,
  officeFace,
  officeRoute,
  PIN_MIN_FACING,
  pinShows,
  shows,
  slerp,
  subsolar,
  toVec,
  toView,
  wrap180,
} from '../scene/globe/globe-math';
import type { Vec3 } from '../scene/globe/globe-math';
import { LAND, WATER } from '../scene/globe/land';
import { readFileSync } from 'node:fs';
import { MAX_RIPPLES as ENGINE_MAX_RIPPLES, MAX_SPIN as ENGINE_MAX_SPIN, SETTLE_SPRING } from '@/lib/globe/engine';
import { RIPPLE, rippleWave, spring } from '@/lib/fluid';
import {
  DIMPLE,
  DROP_DWELL,
  DROP_SCALE,
  FOLLOW,
  MAX_RIPPLES,
  MAX_SPIN,
  SETTLE,
  WAVE_GLSL,
  WAVE_SCALARS,
  WOBBLE,
  WOBBLE_MAX_DEG,
  WOBBLE_PEAK,
  arcBetween,
  bandTilt,
  capSpin,
  dimpleHeight,
  dimpleShape,
  dragDegrees,
  dragTurn,
  fromView,
  horizonPoint,
  kickWobble,
  limbScale,
  newWobble,
  placeRipple,
  pokeKick,
  releaseKick,
  ripplesAlive,
  settleStep,
  stepDimple,
  stepWobble,
  surfaceHeight,
  unbandTilt,
  unprojectToSphere,
} from '../scene/globe/liquid';
import type { RippleSlot, Turn } from '../scene/globe/liquid';

const close = (a: number, b: number, eps = 1e-9) => expect(Math.abs(a - b)).toBeLessThan(eps);
const len = (v: Vec3) => Math.hypot(...v);
const area = (pts: [number, number][]) => {
  let s = 0;
  for (let i = 0; i < pts.length; i++) {
    const [x0, y0] = pts[i]!;
    const [x1, y1] = pts[(i + 1) % pts.length]!;
    s += x0 * y1 - x1 * y0;
  }
  return Math.abs(s) / 2;
};

describe('the sphere and the view', () => {
  it('puts longitude 0 toward the reader, east to the right and north up', () => {
    toVec(0, 0).forEach((c, i) => close(c, [0, 0, 1][i]!));
    toVec(90, 0).forEach((c, i) => close(c, [1, 0, 0][i]!));
    toVec(0, 90).forEach((c, i) => close(c, [0, 1, 0][i]!));
    close(len(toVec(-74, 40.7, 2)), 2);
  });

  it('wraps angles and takes the short way round', () => {
    expect(wrap180(190)).toBe(-170);
    expect(wrap180(-190)).toBe(170);
    expect(wrap180(180)).toBe(-180);
    expect(nearestTurn(170, -170)).toBe(190);
    expect(nearestTurn(-74, 104)).toBe(104);
  });

  it('turns the facing meridian and the tilt to the centre of the view', () => {
    for (const o of GLOBE_OFFICES) {
      const v = toView(toVec(o.face, GLOBE_TILT), o.face, GLOBE_TILT);
      close(v[0], 0);
      close(v[1], 0);
      close(v[2], 1);
    }
    // East of the centre is to the right, north of it is up.
    expect(toView(toVec(10, 0), 0, 0)[0]).toBeGreaterThan(0);
    expect(toView(toVec(0, 10), 0, 0)[1]).toBeGreaterThan(0);
  });

  it('holds the twelve offices west to east', () => {
    expect(GLOBE_OFFICES.map((o) => o.id)).toEqual(['la', 'chicago', 'ny', 'london', 'zurich', 'telaviv', 'riyadh', 'dubai', 'sg', 'hk', 'shanghai', 'tokyo']);
    const lons = GLOBE_OFFICES.map((o) => o.lon);
    expect([...lons].sort((a, b) => a - b)).toEqual(lons);
  });

  it('faces each office by its meridian on the page axis', () => {
    expect(officeFace('la')).toBe(-118);
    expect(officeFace('chicago')).toBe(-88);
    expect(officeFace('ny')).toBe(-74);
    expect(officeFace('london')).toBe(0);
    expect(officeFace('zurich')).toBe(9);
    expect(officeFace('telaviv')).toBe(35);
    expect(officeFace('riyadh')).toBe(47);
    expect(officeFace('dubai')).toBe(55);
    expect(officeFace('sg')).toBe(104);
    expect(officeFace('hk')).toBe(114);
    expect(officeFace('shanghai')).toBe(121);
    expect(officeFace('tokyo')).toBe(140);
    expect(officeFace(undefined)).toBe(0);
  });

  it('rides a stack through its stops, linearly between neighbours', () => {
    const stops = [-74, 0, 104];
    expect(faceAt(stops, 0)).toBe(-74);
    expect(faceAt(stops, 0.25)).toBe(-37);
    expect(faceAt(stops, 0.5)).toBe(0);
    expect(faceAt(stops, 0.75)).toBe(52);
    expect(faceAt(stops, 1)).toBe(104);
    expect(faceAt(stops, -1)).toBe(-74);
    expect(faceAt(stops, 2)).toBe(104);
    // Across the antimeridian it goes the short way.
    expect(faceAt([170, -170], 0.5)).toBe(180);
    expect(faceAt([], 0.5)).toBe(0);
    expect(faceAt([42], 0.5)).toBe(42);
  });

  it('rides the item index through the stops, whole at each item and linear between neighbours', () => {
    const stops = [-74, 0, 104];
    expect(faceAtIndex(stops, 0)).toBe(-74);
    expect(faceAtIndex(stops, 0.5)).toBe(-37);
    expect(faceAtIndex(stops, 1)).toBe(0);
    expect(faceAtIndex(stops, 1.5)).toBe(52);
    expect(faceAtIndex(stops, 2)).toBe(104);
    expect(faceAtIndex(stops, -3)).toBe(-74);
    expect(faceAtIndex(stops, 9)).toBe(104);
    expect(faceAtIndex(stops, Number.NaN)).toBe(-74);
    // Across the antimeridian it goes the short way, and a fraction agrees with faceAt on evenly spaced stops.
    expect(faceAtIndex([170, -170], 0.5)).toBe(180);
    expect(faceAtIndex(stops, 0.75 * 2)).toBe(faceAt(stops, 0.75));
    expect(faceAtIndex([], 1)).toBe(0);
    expect(faceAtIndex([42], 1)).toBe(42);
  });

  it('fits the outline to the shorter side of the host', () => {
    for (const aspect of [0.5, 1, 1.6, 3]) {
      const fov = 20;
      const d = fitDistance(aspect, fov);
      const halfV = (fov / 2) * (Math.PI / 180);
      const halfMin = Math.min(halfV, Math.atan(Math.tan(halfV) * aspect));
      close(Math.tan(Math.asin(1 / d)), GLOBE_FILL * Math.tan(halfMin), 1e-9);
    }
    // A wider host does not move the camera once the height limits.
    close(fitDistance(1.6, 20), fitDistance(3, 20));
  });

  it('draws the outline where the camera sees the sphere end', () => {
    const d = 6;
    const l = limbCircle(d);
    close(l.offset * l.offset + l.radius * l.radius, 1);
    close(l.offset, 1 / d);
  });
});

describe('what shows near the outline', () => {
  it('measures how squarely a point faces the reader', () => {
    close(facing(-74, 22, -74, 22), 1);
    close(facing(16, 22, -74, 22), toView(toVec(16, 22), -74, 22)[2]);
    expect(facing(106, -22, -74, 22)).toBeLessThan(-0.99);
  });

  it('shows a raised point in front and inside the outline only', () => {
    expect(shows([0, 0, 1.05])).toBe(true);
    expect(shows([0, 0, -1.05])).toBe(false);
    expect(shows([RIM + 0.01, 0, 0.2])).toBe(false);
    expect(shows([0, RIM - 0.01, 0.2])).toBe(true);
  });

  it('stands each pin when its office faces the reader and drops it near the outline', () => {
    for (const o of GLOBE_OFFICES) expect(pinShows(o.lon, o.lat, o.face, GLOBE_TILT, true)).toBe(true);
    // Singapore is behind the globe seen from New York, and London from Singapore stands at the outline.
    expect(pinShows(103.82, 1.35, -74, GLOBE_TILT)).toBe(false);
    const ldn = toView(toVec(-0.13, 51.51, 1 + PIN_H), 104, GLOBE_TILT);
    expect(pinShows(-0.13, 51.51, 104, GLOBE_TILT)).toBe(Math.hypot(ldn[0], ldn[1]) < RIM && ldn[2] > 0);
    expect(pinShows(-0.13, 51.51, 104, GLOBE_TILT)).toBe(false);
  });

  it('leaves an unlit pin out while it is side-on, but keeps a lit one', () => {
    // London seen from a view well west of it sits near the outline: facing is positive but small.
    const lon = -0.13;
    const lat = 51.51;
    let view = -170;
    while (facing(lon, lat, view, GLOBE_TILT) < PIN_MIN_FACING - 0.1 && view < 20) view += 1;
    const f = facing(lon, lat, view, GLOBE_TILT);
    expect(f).toBeGreaterThan(0);
    expect(f).toBeLessThan(PIN_MIN_FACING);
    expect(pinShows(lon, lat, view, GLOBE_TILT)).toBe(false);
    expect(pinShows(lon, lat, 0, GLOBE_TILT)).toBe(true);
  });
});

describe('the route drawing on', () => {
  it('runs from none to all, eased at both ends, and holds outside 0 to 1', () => {
    expect(drawEase(-1)).toBe(0);
    expect(drawEase(0)).toBe(0);
    close(drawEase(0.5), 0.5);
    expect(drawEase(1)).toBe(1);
    expect(drawEase(2)).toBe(1);
    expect(drawEase(0.1)).toBeLessThan(0.1);
    expect(drawEase(0.9)).toBeGreaterThan(0.9);
    let last = 0;
    for (let t = 0; t <= 1; t += 0.05) {
      expect(drawEase(t)).toBeGreaterThanOrEqual(last);
      last = drawEase(t);
    }
  });
});

describe('taking hold of the globe', () => {
  it('turns by the arc under the pointer: a radius of drag is a radian at the middle of the ball', () => {
    expect(dragDegrees(0, 0, 200)).toEqual({ lon: 0, lat: 0 });
    expect(dragDegrees(50, 50, 0)).toEqual({ lon: 0, lat: 0 });
    close(Math.abs(dragDegrees(200, 0, 200).lon), 180 / Math.PI, 1e-9);
    // Dragging right brings the west into view, dragging down the north.
    expect(dragDegrees(40, 30, 200).lon).toBeLessThan(0);
    expect(dragDegrees(40, 30, 200).lat).toBeGreaterThan(0);
  });

  it('turns freely in longitude, with no cap', () => {
    const t = dragTurn({ lon: 10, rawLat: GLOBE_TILT }, -4000, 0, 200);
    expect(t.lon).toBeGreaterThan(10 + 360);
  });

  it('keeps the tilt free within 50 degrees of the resting tilt and rubber-bands it past that', () => {
    close(bandTilt(GLOBE_TILT + 49), GLOBE_TILT + 49);
    close(bandTilt(GLOBE_TILT - 50), GLOBE_TILT - 50);
    const over = bandTilt(GLOBE_TILT + 80);
    expect(over).toBeGreaterThan(GLOBE_TILT + 50);
    expect(over).toBeLessThan(GLOBE_TILT + 80);
    expect(bandTilt(GLOBE_TILT + 4000)).toBeLessThan(GLOBE_TILT + 50 + 60);
    // The inverse: taking hold mid-stretch does not jump.
    for (const lat of [GLOBE_TILT + 70, GLOBE_TILT - 90, GLOBE_TILT + 10]) close(bandTilt(unbandTilt(lat)), lat, 1e-6);
  });

  it('caps a release at the liquid globe\'s MAX_SPIN as a vector', () => {
    expect(capSpin(100, -50)).toEqual({ lon: 100, lat: -50 });
    const c = capSpin(3000, 4000);
    close(Math.hypot(c.lon, c.lat), MAX_SPIN, 1e-9);
    close(c.lon / c.lat, 0.75, 1e-9);
    expect(capSpin(Number.NaN, 5)).toEqual({ lon: 0, lat: 5 });
  });

  it('copies the liquid globe\'s own constants', () => {
    expect(SETTLE).toEqual(SETTLE_SPRING);
    expect(SETTLE).toEqual(spring(0.62, 0.1));
    expect(MAX_SPIN).toBe(ENGINE_MAX_SPIN);
    expect(MAX_SPIN).toBe(900);
    expect(MAX_RIPPLES).toBe(ENGINE_MAX_RIPPLES);
    expect(WOBBLE).toEqual(spring(0.78, 0.62));
    expect(RIPPLE).toEqual({ speed: 3.4, width: 0.34, amplitude: 0.055, life: 1.15 });
    expect(DIMPLE).toEqual({ width: 0.3, depth: 0.05, easeIn: 0.18, easeOut: 0.26 });
  });
});

describe('settling on the page\'s meridian', () => {
  const dt = 1 / 60;
  const fresh = (lon: number, lat = GLOBE_TILT): Turn => ({
    lon: { value: lon, velocity: 0 },
    lat: { value: lat, velocity: 0 },
  });
  const run = (turn: Turn, face: number, frames: number, onFrame?: (i: number) => void) => {
    let last = -1;
    for (let i = 0; i < frames; i++) {
      onFrame?.(i);
      if (!settleStep(turn, face, GLOBE_TILT, dt)) {
        last = i;
        break;
      }
    }
    return last;
  };

  it('follows a target that moves with the tape closely and without ringing', () => {
    // A steady turn of 60 degrees a second (a wheel moving through the cities): the follow spring trails by a small,
    // constant amount and never passes the target; the release spring trails by more.
    const trail = (follow: boolean) => {
      const t = fresh(0);
      let worst = 0;
      let over = 0;
      for (let i = 1; i <= 120; i++) {
        const target = (60 * i) / 60;
        settleStep(t, target, GLOBE_TILT, dt, follow);
        if (i > 60) worst = Math.max(worst, target - t.lon.value);
        over = Math.max(over, t.lon.value - target);
      }
      return { worst, over };
    };
    const f = trail(true);
    expect(f.over).toBe(0);
    expect(f.worst).toBeLessThan(6);
    expect(f.worst).toBeLessThan(trail(false).worst);
    // The follow spring is critically damped, about a quarter second.
    expect(FOLLOW.damping * FOLLOW.damping).toBeCloseTo(4 * FOLLOW.stiffness * FOLLOW.mass, 6);
    expect(2 * Math.PI / Math.sqrt(FOLLOW.stiffness / FOLLOW.mass)).toBeCloseTo(0.25, 6);
    // Once the target stops, it arrives exactly and stops asking, without a rebound past it.
    const t = fresh(0);
    let frames = 0;
    let past = 0;
    while (settleStep(t, 40, GLOBE_TILT, dt, true) && frames++ < 600) past = Math.max(past, t.lon.value - 40);
    expect(t.lon).toEqual({ value: 40, velocity: 0 });
    expect(past).toBeLessThan(0.01);
    expect(frames).toBeLessThan(90);
    expect(DROP_DWELL).toBeGreaterThan(0.2);
    expect(DROP_DWELL).toBeLessThan(0.5);
  });

  it('asks for no frame when it is already there', () => {
    const t = fresh(104);
    expect(settleStep(t, 104, GLOBE_TILT, dt)).toBe(false);
    expect(t.lon).toEqual({ value: 104, velocity: 0 });
  });

  it('arrives exactly, with a small overshoot, and then stops asking', () => {
    const t = fresh(0);
    let peak = 0;
    const done = run(t, 55, 600, () => {
      peak = Math.max(peak, t.lon.value);
    });
    expect(done).toBeGreaterThan(10);
    expect(done).toBeLessThan(150);
    expect(t.lon.value).toBe(55);
    expect(t.lat.value).toBe(GLOBE_TILT);
    expect(peak).toBeGreaterThan(55);
    // The overshoot is small: a few percent of the travel.
    expect(peak).toBeLessThan(55 * 1.1);
    expect(settleStep(t, 55, GLOBE_TILT, dt)).toBe(false);
  });

  it('takes the short way round the back', () => {
    const t = fresh(170);
    run(t, -170, 600);
    expect(t.lon.value).toBe(-170);
    const u = fresh(170);
    settleStep(u, -170, GLOBE_TILT, dt);
    expect(u.lon.value).toBeGreaterThan(170);
  });

  it('retargets mid-flight from where it is and how fast it goes, without a jump', () => {
    const t = fresh(0);
    for (let i = 0; i < 12; i++) settleStep(t, 100, GLOBE_TILT, dt);
    const before = { ...t.lon };
    expect(before.velocity).toBeGreaterThan(50);
    settleStep(t, 20, GLOBE_TILT, 1e-6);
    close(t.lon.value, before.value, 1e-2);
    close(t.lon.velocity, before.velocity, 1);
    // A step of a frame later is continuous in position too.
    const a = t.lon.value;
    settleStep(t, 20, GLOBE_TILT, dt);
    expect(Math.abs(t.lon.value - a)).toBeLessThan(Math.abs(before.velocity) * dt * 1.5 + 1);
    run(t, 20, 900);
    expect(t.lon.value).toBe(20);
  });

  it('carries a hard flick and brings it home the short way, never more than one and a half turns', () => {
    for (const sign of [1, -1]) {
      const t = fresh(33);
      t.lon.velocity = sign * MAX_SPIN;
      t.lat.velocity = sign * MAX_SPIN * 0.5;
      let travelled = 0;
      let prev = t.lon.value;
      let frames = 0;
      while (settleStep(t, 33, GLOBE_TILT, dt) && frames++ < 2000) {
        travelled += Math.abs(t.lon.value - prev);
        prev = t.lon.value;
      }
      expect(frames).toBeLessThan(2000);
      expect(travelled).toBeLessThan(540);
      expect(t.lon.value).toBe(33);
      expect(t.lat.value).toBe(GLOBE_TILT);
    }
  });

  it('forgets whole turns the reader made once it is home', () => {
    const t = fresh(33 + 720 + 4);
    run(t, 33, 900);
    expect(t.lon.value).toBe(33);
  });
});

describe('the point under the pointer', () => {
  const d = fitDistance(1, 20);
  const heightPx = 400;
  const radiusPx = (GLOBE_FILL * heightPx) / 2;

  it('is the middle of the ball at the middle of the host, and nothing outside the outline', () => {
    const c = unprojectToSphere(0, 0, heightPx, 20, d)!;
    close(c[0], 0);
    close(c[1], 0);
    close(c[2], 1);
    expect(unprojectToSphere(radiusPx * 1.02, 0, heightPx, 20, d)).toBeNull();
    expect(unprojectToSphere(radiusPx * 0.98, 0, heightPx, 20, d)).not.toBeNull();
    expect(unprojectToSphere(1000, 1000, heightPx, 20, d)).toBeNull();
    expect(unprojectToSphere(0, 0, 0, 20, d)).toBeNull();
  });

  it('lands on the near side of the unit sphere, right and up as the pointer is', () => {
    for (const [x, y] of [
      [50, 30],
      [-120, 80],
      [0, -150],
    ] as const) {
      const v = unprojectToSphere(x, y, heightPx, 20, d)!;
      close(Math.hypot(...v), 1, 1e-12);
      expect(v[2]).toBeGreaterThan(0);
      expect(Math.sign(v[0])).toBe(Math.sign(x));
      expect(Math.sign(v[1])).toBe(Math.sign(y));
    }
  });

  it('is the exact inverse of the camera: projecting the point back lands under the pointer', () => {
    const halfV = (20 / 2) * (Math.PI / 180);
    for (const [x, y] of [
      [60, -40],
      [-140, 100],
    ] as const) {
      const v = unprojectToSphere(x, y, heightPx, 20, d)!;
      const px = (v[0] / (d - v[2])) * (heightPx / 2) / Math.tan(halfV);
      const py = (v[1] / (d - v[2])) * (heightPx / 2) / Math.tan(halfV);
      close(px, x, 1e-8);
      close(py, y, 1e-8);
    }
  });

  it('turns back into the globe\'s own coordinates, so a mark stays stuck to the ground as the globe turns', () => {
    for (const [lon, lat] of [
      [0, 22],
      [104, -10],
      [-170, 60],
    ] as const) {
      const v: Vec3 = [0.3, -0.2, Math.sqrt(1 - 0.13)];
      const b = fromView(v, lon, lat);
      close(len(b), 1, 1e-12);
      toView(b, lon, lat).forEach((c, i) => close(c, v[i]!, 1e-12));
    }
    // A point struck under the pointer, then the globe turns: it is where the turn carries that ground.
    const struck = unprojectToSphere(70, 20, 400, 20, fitDistance(1, 20))!;
    const ground = fromView(struck, 10, 22);
    const later = toView(ground, 40, 22);
    expect(later[0]).toBeLessThan(struck[0]);
    close(len(later), 1, 1e-12);
  });
});

describe('the waves', () => {
  const slot = (t0: number, k = 1): RippleSlot => ({ b: [0, 0, 1], t0, k });

  it('puts a wave in a free slot, then over the oldest: a fourth replaces the first', () => {
    const slots: (RippleSlot | null)[] = [null, null, null];
    expect(placeRipple(slots, slot(0), 0)).toBe(0);
    expect(placeRipple(slots, slot(0.1), 0.1)).toBe(1);
    expect(placeRipple(slots, slot(0.2), 0.2)).toBe(2);
    expect(placeRipple(slots, slot(0.3), 0.3)).toBe(0);
    expect(slots[0]!.t0).toBe(0.3);
    expect(placeRipple(slots, slot(0.4), 0.4)).toBe(1);
    // A wave past its life leaves its slot free.
    const old: (RippleSlot | null)[] = [slot(0), slot(5), slot(5)];
    expect(placeRipple(old, slot(5.1), 5.1)).toBe(0);
    expect(ripplesAlive([slot(0)], 0.5)).toBe(true);
    expect(ripplesAlive([slot(0)], RIPPLE.life + 0.01)).toBe(false);
    expect(ripplesAlive([null, null, null], 0)).toBe(false);
  });

  it('sums the site\'s own wave: the same numbers as rippleWave, at half strength for a drop', () => {
    const slots: (RippleSlot | null)[] = [slot(0), slot(0.2, DROP_SCALE), null];
    const dimple = { b: [0, 0, 1] as Vec3, amount: 0 };
    for (const a of [0, 0.4, 0.9, 1.6, 2.8]) {
      const n = toVec((a * 180) / Math.PI, 0);
      const want =
        rippleWave({ age: 0.5, distance: a }) +
        rippleWave({ age: 0.3, distance: arcBetween(n, [0, 0, 1]) }, { amplitude: RIPPLE.amplitude * DROP_SCALE });
      close(surfaceHeight(n, slots, 0.5, dimple), want, 1e-12);
    }
    expect(surfaceHeight([0, 1, 0], [null, null, null], 0, dimple)).toBe(0);
  });

  it('runs the GLSL wave to the same numbers as rippleWave at sample points', () => {
    const body = WAVE_SCALARS.replace(/\bfloat\s+(\w+)\s*\(([^)]*)\)\s*\{/g, (_m, name: string, args: string) => `function ${name}(${args.replace(/float\s+/g, '')}) {`)
      .replace(/\bfloat\s+(\w+)\s*=/g, 'const $1 =')
      .replace(/\bexp\(/g, 'Math.exp(')
      .replace(/\babs\(/g, 'Math.abs(');
    const fns = new Function(`${body}; return { rcRipple, rcDimple };`)() as {
      rcRipple: (d: number, age: number, k: number) => number;
      rcDimple: (d: number, amount: number) => number;
    };
    let nonzero = 0;
    for (let age = -0.2; age <= RIPPLE.life + 0.2; age += 0.0731) {
      for (let d = 0; d <= Math.PI; d += 0.0617) {
        for (const k of [1, DROP_SCALE]) {
          const glsl = fns.rcRipple(d, age, k);
          const site = rippleWave({ age, distance: d }, { amplitude: RIPPLE.amplitude * k });
          close(glsl, site, 1e-12);
          if (site !== 0) nonzero++;
        }
      }
    }
    expect(nonzero).toBeGreaterThan(200);
    // The crest of a fresh full ripple is the site's amplitude, and the wave is gone when its life is up.
    close(fns.rcRipple(RIPPLE.speed * 0.3, 0.3, 1), rippleWave({ age: 0.3, distance: RIPPLE.speed * 0.3 }), 1e-12);
    expect(fns.rcRipple(0.5, RIPPLE.life, 1)).toBe(0);
    expect(fns.rcRipple(0.5, -1, 1)).toBe(0);
    for (let d = 0; d <= 1; d += 0.05) for (const a of [0, 0.5, 1]) close(fns.rcDimple(d, a), dimpleHeight(d, a), 1e-12);
  });

  it('interpolates the site\'s constants into the shader, so they cannot drift', () => {
    for (const n of [RIPPLE.speed, RIPPLE.width, RIPPLE.amplitude, RIPPLE.life, DIMPLE.width, DIMPLE.depth]) {
      expect(WAVE_GLSL).toContain(String(n));
    }
    expect(WAVE_GLSL).toContain(`uRip[${MAX_RIPPLES}]`);
    // Every vertex shader of the scene takes the one chunk.
    const src = readFileSync(new URL('../scene/globe/GlobeScene.tsx', import.meta.url), 'utf8');
    expect(src.match(/\$\{WAVE_GLSL\}/g)?.length).toBeGreaterThanOrEqual(4);
  });

  it('is exactly nothing at rest, so the globe looks as it did', () => {
    const rest = { b: [0, 0, 1] as Vec3, amount: 0 };
    for (const o of GLOBE_OFFICES) expect(surfaceHeight(toVec(o.lon, o.lat), [null, null, null], 3, rest)).toBe(0);
    expect(Math.abs(dimpleHeight(0.3, 0))).toBe(0);
  });
});

describe('the held press', () => {
  it('sinks into a Gaussian dimple at most 0.05 of the radius deep and 0.3 radians wide', () => {
    close(dimpleHeight(0, 1), -0.05);
    close(dimpleHeight(0.3, 1), -0.05 * Math.exp(-0.5), 1e-12);
    expect(dimpleHeight(1.5, 1)).toBeGreaterThan(-1e-6);
    expect(dimpleHeight(0, 0)).toBeCloseTo(0, 12);
  });

  it('eases in over about 180 ms and out over about 260 ms', () => {
    let a = 0;
    let t = 0;
    while (a < 1) {
      a = stepDimple(a, true, 1 / 60);
      t += 1 / 60;
    }
    expect(t).toBeGreaterThan(0.17);
    expect(t).toBeLessThan(0.2);
    t = 0;
    while (a > 0) {
      a = stepDimple(a, false, 1 / 60);
      t += 1 / 60;
    }
    expect(t).toBeGreaterThan(0.25);
    expect(t).toBeLessThan(0.28);
    expect(dimpleShape(0)).toBe(0);
    expect(dimpleShape(1)).toBe(1);
    expect(dimpleShape(0.5)).toBe(0.5);
  });
});

describe('the rocking', () => {
  const swing = (kick: { x: number; y: number }) => {
    const w = newWobble();
    kickWobble(w, kick);
    let peak = 0;
    let frames = 0;
    while (stepWobble(w, 1 / 60) && frames++ < 1200) peak = Math.max(peak, Math.hypot(w.x.value, w.y.value));
    return { peak, frames, w };
  };

  it('is an under-damped spring that settles on zero', () => {
    expect(WOBBLE.damping / (2 * Math.sqrt(WOBBLE.stiffness * WOBBLE.mass))).toBeLessThan(1);
    const { frames, w } = swing({ x: 40, y: -30 });
    expect(frames).toBeLessThan(1200);
    expect(w.x).toEqual({ value: 0, velocity: 0 });
    expect(w.y).toEqual({ value: 0, velocity: 0 });
  });

  it('is nothing at the centre of the ball and about 4 degrees at the edge, about the axis of the poke', () => {
    expect(pokeKick([0, 0, 1])).toEqual({ x: -0, y: 0 });
    const right = pokeKick([0.98, 0, 0.2]);
    expect(right.y).toBeGreaterThan(0);
    close(right.x, 0);
    const top = pokeKick([0, 0.98, 0.2]);
    expect(top.x).toBeLessThan(0);
    const { peak } = swing(pokeKick([0.98, 0, 0.2]));
    expect(peak).toBeGreaterThan(3.5);
    expect(peak).toBeLessThanOrEqual(WOBBLE_MAX_DEG + 1e-6);
    expect(WOBBLE_PEAK).toBeGreaterThan(0);
  });

  it('kicks in proportion to the release speed, and never past the strongest poke', () => {
    const slow = swing(releaseKick(100, 0)).peak;
    const fast = swing(releaseKick(MAX_SPIN, 0)).peak;
    expect(fast).toBeGreaterThan(slow * 5);
    expect(fast).toBeLessThanOrEqual(WOBBLE_MAX_DEG);
    const w = newWobble();
    for (let i = 0; i < 6; i++) kickWobble(w, pokeKick([0.98, 0, 0.2]));
    let peak = 0;
    while (stepWobble(w, 1 / 60)) peak = Math.max(peak, Math.abs(w.y.value));
    expect(peak).toBeLessThanOrEqual(WOBBLE_MAX_DEG + 1e-6);
  });
});

describe('the outline', () => {
  it('is the resting ring when the surface has not moved, and swells with the wave', () => {
    const d = fitDistance(1, 20);
    expect(limbScale(0, d)).toBe(1);
    close(limbScale(0.05, d), 1.05, 0.003);
    expect(limbScale(-0.03, d)).toBeLessThan(1);
    expect(WAVE_GLSL).not.toContain('rcLimbScale');
  });

  it('samples the wave at the surface point on that part of the horizon', () => {
    const d = fitDistance(1, 20);
    for (const a of [0, 1, 2.5, 4]) {
      const h = horizonPoint(a, d);
      close(len(h), 1, 1e-12);
      close(h[2], 1 / d, 1e-12);
      close(Math.atan2(h[1], h[0]), wrap180((a * 180) / Math.PI) * (Math.PI / 180), 1e-9);
    }
  });
});

describe('the scene\'s files', () => {
  it('asks for frames from the stage only, never its own requestAnimationFrame', () => {
    for (const f of ['GlobeScene.tsx', 'Globe.tsx', 'liquid.ts', 'globe-math.ts']) {
      const src = readFileSync(new URL(`../scene/globe/${f}`, import.meta.url), 'utf8');
      expect(src).not.toContain('requestAnimationFrame');
    }
  });
});

describe('the sun', () => {
  it('stands over the Tropic of Capricorn at the December solstice and of Cancer in June', () => {
    expect(subsolar(new Date('2026-12-21T20:50:00Z')).lat).toBeCloseTo(-23.44, 1);
    expect(subsolar(new Date('2026-06-21T08:24:00Z')).lat).toBeCloseTo(23.44, 1);
  });

  it('crosses the equator at the March equinox', () => {
    expect(Math.abs(subsolar(new Date('2026-03-20T14:46:00Z')).lat)).toBeLessThan(0.05);
  });

  it('is over Greenwich near noon UTC, with the equation of time', () => {
    // 21 December: the sun is about 2 minutes past Greenwich at 12:00 UTC (half a degree west).
    expect(subsolar(new Date('2026-12-21T12:00:00Z')).lon).toBeCloseTo(-0.5, 0);
    // 11 February: the sun is about 14 minutes behind the clock (3.5 degrees east at noon).
    const feb = subsolar(new Date('2026-02-11T12:00:00Z')).lon;
    expect(feb).toBeGreaterThan(3);
    expect(feb).toBeLessThan(4);
    // Six hours later it is a quarter of the way round to the west.
    expect(subsolar(new Date('2026-12-21T18:00:00Z')).lon).toBeCloseTo(-90.5, 0);
  });

  it('says which office is in the dark', () => {
    const at = (iso: string) =>
      Object.fromEntries(GLOBE_OFFICES.map((o) => [o.id, isNight(o.lon, o.lat, new Date(iso))]));
    // Before a winter sunrise in the three American offices (4:00 in Los Angeles, 7:00 in New York), noon in London, midday
    // across Europe and the Middle East, night in Asia (20:00 in Singapore, 21:00 in Tokyo).
    expect(at('2026-12-21T12:00:00Z')).toEqual({
      la: true, chicago: true, ny: true, london: false, zurich: false, telaviv: false, riyadh: false, dubai: false, sg: true, hk: true, shanghai: true, tokyo: true,
    });
    // In June: 5:00 in Los Angeles still dark, 7:00 in Chicago light, the rest of the west and middle light, Asia dark.
    expect(at('2026-06-21T12:00:00Z')).toEqual({
      la: true, chicago: false, ny: false, london: false, zurich: false, telaviv: false, riyadh: false, dubai: false, sg: true, hk: true, shanghai: true, tokyo: true,
    });
    // 3:00 in London: the Americas and Riyadh dark, Dubai just after its sunrise, Asia in daylight (11:00 in Singapore, 12:00 in Tokyo).
    expect(at('2026-12-07T03:00:00Z')).toEqual({
      la: true, chicago: true, ny: true, london: true, zurich: true, telaviv: true, riyadh: true, dubai: false, sg: false, hk: false, shanghai: false, tokyo: false,
    });
  });
});

describe('the land', () => {
  it('has closed rings within the sphere', () => {
    for (const ring of [...LAND, ...WATER]) {
      expect(ring.length).toBeGreaterThanOrEqual(3);
      for (const [lon, lat] of ring) {
        expect(lat).toBeGreaterThanOrEqual(-90);
        expect(lat).toBeLessThanOrEqual(90);
        expect(lon).toBeGreaterThanOrEqual(-180);
        expect(lon).toBeLessThan(200);
      }
    }
  });

  it.each<[string, number, number, boolean]>([
    ['the American Midwest', -100, 40, true],
    ['the Amazon', -60, -10, true],
    ['the Sahara', 10, 22, true],
    ['Germany', 10, 50, true],
    ['Siberia', 105, 62, true],
    ['Australia', 135, -25, true],
    ['Chukotka', 175, 67, true],
    ['England', -1.5, 52.5, true],
    ['the North Atlantic', -40, 35, false],
    ['the Pacific', -150, 0, false],
    ['the Indian Ocean', 80, -20, false],
    ['the Mediterranean', 18, 35, false],
    ['the Black Sea', 34, 43.2, false],
    ['the Caspian', 51, 42, false],
    ['Hudson Bay', -86, 60, false],
  ])('%s', (_, lon, lat, land) => {
    expect(isLand(lon, lat)).toBe(land);
  });

  it('puts every office on land', () => {
    // Singapore is an island off the peninsula's tip: allow a dot's width.
    for (const o of GLOBE_OFFICES) {
      const near = [0, 1, -1].some((d) => isLand(o.lon + d, o.lat) || isLand(o.lon, o.lat + d));
      expect(near).toBe(true);
    }
  });

  it('dots about three in ten of the globe, evenly spaced', () => {
    const dots = landDots(2.5);
    const all = Math.round(41_253 / (2.5 * 2.5));
    expect(dots.length / all).toBeGreaterThan(0.24);
    expect(dots.length / all).toBeLessThan(0.36);
    expect(landDots(2.5)).toBe(dots);
  });
});

describe('the route', () => {
  it('follows the great circle and rises in the middle', () => {
    const a = toVec(-74.01, 40.71);
    const b = toVec(-0.13, 51.51);
    const pts = greatArc(a, b, 32);
    pts[0]!.forEach((c, i) => close(c, a[i]!));
    pts[32]!.forEach((c, i) => close(c, b[i]!));
    close(len(pts[16]!), 1 + arcLift(a, b), 1e-9);
    // Every point lies in the plane of the two cities and the centre.
    const n: Vec3 = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    for (const p of pts) close(dot(p, n), 0, 1e-9);
    const mid = slerp(a, b, 0.5);
    close(len(mid), 1);
  });

  it('flies the longer leg higher', () => {
    const at = (id: string) => {
      const o = GLOBE_OFFICES.find((x) => x.id === id)!;
      return toVec(o.lon, o.lat);
    };
    const [ny, ldn, sg] = [at('ny'), at('london'), at('sg')];
    expect(arcLift(ldn!, sg!)).toBeGreaterThan(arcLift(ny!, ldn!));
  });

  it('inks New York to Tokyo in one run from 0 to 1, a leg between each pair of offices', () => {
    const legs = officeRoute(16);
    expect(legs).toHaveLength(GLOBE_OFFICES.length - 1);
    const f = legs.flatMap((leg) => leg.f);
    expect(f[0]).toBe(0);
    close(f[f.length - 1]!, 1);
    for (let i = 1; i < f.length; i++) expect(f[i]!).toBeGreaterThanOrEqual(f[i - 1]!);
    for (let i = 1; i < legs.length; i++) close(legs[i - 1]!.f[legs[i - 1]!.f.length - 1]!, legs[i]!.f[0]!);
  });
});

describe('the night in the still', () => {
  it('shows none with the sun in front and the whole disc with it behind', () => {
    expect(nightOutline([0, 0, 1])).toEqual([]);
    expect(area(nightOutline([0, 0, -1], 180))).toBeCloseTo(Math.PI, 2);
  });

  it('darkens the half away from a sun beside the globe', () => {
    const pts = nightOutline([1, 0, 0], 360);
    expect(area(pts)).toBeCloseTo(Math.PI / 2, 2);
    for (const [x] of pts) expect(x).toBeLessThan(1e-6);
  });

  it('shows a crescent when the sun is half in front', () => {
    const s: Vec3 = [Math.SQRT1_2, 0, Math.SQRT1_2];
    const a = area(nightOutline(s, 360));
    expect(a).toBeGreaterThan(0.1);
    expect(a).toBeLessThan(Math.PI / 2);
    const b = area(nightOutline([Math.SQRT1_2, 0, -Math.SQRT1_2], 360));
    expect(b).toBeGreaterThan(Math.PI / 2);
    expect(a + b).toBeCloseTo(Math.PI, 2);
  });
});

describe('server render', () => {
  it('sends the still and no canvas, with no night until the client knows the time', () => {
    const html = renderToString(createElement(Globe, { office: 'london', className: 'rc-scene--square' }));
    expect(html).toContain('data-rc-scene="globe"');
    expect(html).toContain('rc-globe-still');
    expect(html).toContain('rc-globe-still-pin--on');
    expect(html).not.toContain('<canvas');
    expect(html).not.toContain('rc-globe-still-night');
    expect(html).toContain('aria-hidden="true"');
  });

  it('draws the night side once given the time, and only the facing hemisphere', () => {
    const html = renderToString(
      createElement(GlobeStill, { lon: 104, office: 'sg', time: Date.parse('2026-12-07T12:00:00Z') }),
    );
    expect(html).toContain('rc-globe-still-night');
    // Facing Singapore, New York is on the far side and London at the outline: the six offices of the Gulf and Asia show, Singapore's lit.
    expect(html.match(/<g class="rc-globe-still-pin[ "]/g)?.length).toBe(6);
    expect(html).toContain('rc-globe-still-pin--on');
  });

  it('names the host only when asked', () => {
    expect(renderToString(createElement(Globe, { office: 'ny' }))).not.toContain('role="img"');
    expect(renderToString(createElement(Globe, { office: 'ny', label: 'Our offices' }))).toContain(
      'aria-label="Our offices"',
    );
  });
});

describe('the globe follows the tape', () => {
  it('turns with the stack\'s item index on both pages, and the drop wave waits for the page to stay', () => {
    const firm = readFileSync(new URL('../journey/FirmChapter.tsx', import.meta.url), 'utf8');
    const contact = readFileSync(new URL('../ContactPage.tsx', import.meta.url), 'utf8');
    // "Who we are" no longer hands the globe a meridian per row: it follows the stack like Contact's does.
    expect(firm).toMatch(/<Globe[^>]*stackId=\{FIRM_OFFICES_STACK_ID\}/s);
    expect(firm).not.toMatch(/<Globe[^>]*\blon=/s);
    expect(contact).toMatch(/<Globe[^>]*stackId=\{OFFICES_STACK_ID\}/s);
    const scene = readFileSync(new URL('../scene/globe/GlobeScene.tsx', import.meta.url), 'utf8');
    expect(scene).toContain('faceAtIndex(stops, stack.at)');
    expect(scene).toContain('DROP_DWELL');
    expect(scene).not.toMatch(/faceAt\(stops, stack\.p\)/);
  });
});
