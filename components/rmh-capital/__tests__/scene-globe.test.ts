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
  NUDGE_MAX,
  PIN_H,
  RIM,
  arcLift,
  dot,
  drawEase,
  dragNudge,
  faceAt,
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

describe('the pointer drag', () => {
  it('is still without a drag and on an empty host', () => {
    expect(dragNudge(0, 0, 400)).toEqual({ lon: 0, lat: 0 });
    expect(dragNudge(50, 50, 0)).toEqual({ lon: 0, lat: 0 });
  });

  it('brings the west into view dragging right and the north dragging down', () => {
    const n = dragNudge(40, 30, 400);
    expect(n.lon).toBeLessThan(0);
    expect(n.lat).toBeGreaterThan(0);
  });

  it('never turns the globe 15 degrees or more', () => {
    for (const [dx, dy] of [
      [400, 0],
      [0, -400],
      [3000, 3000],
      [-1e6, 2],
    ] as const) {
      const n = dragNudge(dx, dy, 400);
      expect(Math.hypot(n.lon, n.lat)).toBeLessThan(NUDGE_MAX + 1e-9);
    }
    // A short drag is close to linear.
    const small = dragNudge(10, 0, 400);
    expect(small.lon).toBeCloseTo(-1.5, 1);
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
