// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { SCENE_MIN_WIDTH, nextMounted, proximityOf, readSceneEnv, sceneAllowed } from '../scene/decide';
import type { SceneEnv } from '../scene/decide';
import { damp, easePointer, pointerIn } from '../scene/pointer';
import {
  CAMERA_OFFSET,
  OVERHANG,
  RISE,
  cameraOnRibbon,
  fitDistance,
  ribbonFrame,
  ribbonMesh,
  ribbonPoint,
  riseAt,
  stillPoint,
} from '../scene/arc/ribbon-math';
import { HEX_TILT_DEG, hexRotation } from '../scene/hex/hex-shape';
import { Scene } from '../scene/Scene';
import { HexMark } from '../scene/hex/HexMark';
import { ArcRibbon } from '../scene/arc/ArcRibbon';

const OK: SceneEnv = {
  client: true,
  webgl: true,
  reducedMotion: false,
  finePointer: true,
  width: 1440,
  lowEnd: false,
  failed: false,
};

describe('when a scene mounts', () => {
  it('allows a capable desktop', () => {
    expect(sceneAllowed(OK)).toBe(true);
  });

  it.each<[string, Partial<SceneEnv>]>([
    ['the server', { client: false }],
    ['no WebGL', { webgl: false }],
    ['reduced motion or Still', { reducedMotion: true }],
    ['a low-end device', { lowEnd: true }],
    ['a stage that already failed', { failed: true }],
    ['a coarse pointer under 820px', { finePointer: false, width: SCENE_MIN_WIDTH - 1 }],
  ])('refuses %s', (_, patch) => {
    expect(sceneAllowed({ ...OK, ...patch })).toBe(false);
    expect(nextMounted(true, { ...OK, ...patch }, 'near')).toBe(false);
  });

  it('allows a coarse pointer at 820px or wider (a tablet in landscape)', () => {
    expect(sceneAllowed({ ...OK, finePointer: false, width: SCENE_MIN_WIDTH })).toBe(true);
  });

  it('mounts within one screen, keeps it to two, drops it beyond', () => {
    expect(nextMounted(false, OK, 'near')).toBe(true);
    expect(nextMounted(false, OK, 'keep')).toBe(false);
    expect(nextMounted(true, OK, 'keep')).toBe(true);
    expect(nextMounted(true, OK, 'far')).toBe(false);
    expect(nextMounted(false, OK, 'far')).toBe(false);
  });

  it('reads proximity from the two observers', () => {
    expect(proximityOf(true, true)).toBe('near');
    expect(proximityOf(false, true)).toBe('keep');
    expect(proximityOf(false, false)).toBe('far');
  });

  it('reads a server environment as not a client', () => {
    expect(readSceneEnv(false).client).toBe(false);
    expect(sceneAllowed(readSceneEnv(false))).toBe(false);
  });
});

describe('the ribbon and the camera on it', () => {
  const N = 6;

  it('rises from 0 at the first station to 1 at the last, flat outside them', () => {
    expect(riseAt(0, N)).toBeCloseTo(0, 6);
    expect(riseAt(N - 1, N)).toBeCloseTo(1, 6);
    expect(riseAt(-OVERHANG, N)).toBeCloseTo(0, 6);
    expect(riseAt(N - 1 + OVERHANG, N)).toBeCloseTo(1, 6);
    for (let s = 0; s < N - 1; s += 0.25) expect(riseAt(s + 0.25, N)).toBeGreaterThan(riseAt(s, N));
  });

  it('is centred on x = 0 and RISE high', () => {
    expect(ribbonPoint(0, N)[0]).toBeCloseTo(-ribbonPoint(N - 1, N)[0], 6);
    expect(ribbonPoint(N - 1, N)[1]).toBeCloseTo(RISE, 6);
  });

  it('has an orthonormal frame whose face turns toward a camera in front', () => {
    for (const s of [0, 1.5, 3, 5]) {
      const { tangent, side, up } = ribbonFrame(s, N);
      const dot = (a: number[], b: number[]) => a[0]! * b[0]! + a[1]! * b[1]! + a[2]! * b[2]!;
      expect(dot(tangent, side)).toBeCloseTo(0, 6);
      expect(dot(tangent, up)).toBeCloseTo(0, 6);
      expect(dot(side, up)).toBeCloseTo(0, 6);
      expect(up[2]).toBeGreaterThan(0.5);
    }
  });

  it('rides from the first station to the last as p goes 0 to 1, and clamps', () => {
    const first = cameraOnRibbon(0, N);
    const last = cameraOnRibbon(1, N);
    expect(last.position[0]).toBeGreaterThan(first.position[0]);
    expect(cameraOnRibbon(-2, N)).toEqual(first);
    expect(cameraOnRibbon(Number.NaN, N)).toEqual(first);
    expect(cameraOnRibbon(7, N)).toEqual(last);
    // At distance 1 the camera sits CAMERA_OFFSET from its target and looks just ahead of the ridden station.
    for (const p of [0, 0.4, 1]) {
      const pose = cameraOnRibbon(p, N);
      for (let i = 0; i < 3; i++) expect(pose.position[i]! - pose.target[i]!).toBeCloseTo(CAMERA_OFFSET[i]!, 6);
      expect(pose.target[0]).toBeGreaterThanOrEqual(ribbonPoint(p * (N - 1), N)[0] - 1e-9);
    }
  });

  it('moves monotonically along x', () => {
    let prev = -Infinity;
    for (let p = 0; p <= 1.0001; p += 0.05) {
      const x = cameraOnRibbon(p, N).position[0];
      expect(x).toBeGreaterThan(prev);
      prev = x;
    }
  });

  it('blends into an overview from distance 1 to 1.5 that pans less', () => {
    const near = cameraOnRibbon(1, N, 1);
    const far = cameraOnRibbon(1, N, 1.5);
    expect(Math.abs(far.target[0])).toBeLessThan(Math.abs(near.target[0]));
    expect(far.target[1]).toBeCloseTo(RISE * 0.42, 6);
  });

  it('pulls back far enough to frame the whole ribbon in an overview', () => {
    expect(fitDistance(1, 2, N)).toBe(1);
    expect(fitDistance(1, 1, N)).toBeCloseTo(1.35, 6);
    expect(fitDistance(1.5, 2, N)).toBeGreaterThan(fitDistance(1.5, 6, N));
    expect(fitDistance(1.5, 6, N)).toBeGreaterThanOrEqual(1.5);
  });

  it('builds a closed paper strip with faces and edges', () => {
    const m = ribbonMesh(N, 20);
    expect(m.positions.length % 3).toBe(0);
    expect(m.indices.length % 3).toBe(0);
    expect(m.groups.map((g) => g.materialIndex)).toEqual([0, 1]);
    expect(m.groups[0]!.count + m.groups[1]!.count).toBe(m.indices.length);
    const vertices = m.positions.length / 3;
    expect(Math.max(...m.indices)).toBeLessThan(vertices);
  });

  it('projects the still inside its box', () => {
    const [x0, y0] = stillPoint(-OVERHANG, N, 600, 170, 26);
    const [x1, y1] = stillPoint(N - 1 + OVERHANG, N, 600, 170, 26);
    expect(x0).toBeCloseTo(26, 6);
    expect(x1).toBeCloseTo(574, 6);
    expect(y0).toBeCloseTo(144, 6);
    expect(y1).toBeCloseTo(26, 6);
  });
});

describe('the pointer and the mark', () => {
  it('maps the pointer over a host to -1..1, y up, clamped', () => {
    const rect = { left: 100, top: 100, width: 200, height: 100 };
    expect(pointerIn(rect, 200, 150)).toEqual({ x: 0, y: -0 });
    expect(pointerIn(rect, 300, 100)).toEqual({ x: 1, y: 1 });
    expect(pointerIn(rect, 0, 900)).toEqual({ x: -1, y: -1 });
    expect(pointerIn({ left: 0, top: 0, width: 0, height: 0 }, 5, 5)).toEqual({ x: 0, y: 0 });
  });

  it('eases toward the target and reports when it settles', () => {
    const p = { x: 0, y: 0 };
    const target = { x: 1, y: -1 };
    let frames = 0;
    while (easePointer(p, target, 16) && frames < 1000) frames++;
    expect(p).toEqual(target);
    expect(frames).toBeGreaterThan(5);
    expect(easePointer(p, target, 16)).toBe(false);
  });

  it('damps a value without overshoot', () => {
    expect(damp(0, 1, 4, 0.016)).toBeGreaterThan(0);
    expect(damp(0, 1, 4, 0.016)).toBeLessThan(1);
    expect(damp(0, 1, 4, 10)).toBeLessThan(1);
  });

  it('tilts the mark at most 10 degrees toward the pointer', () => {
    const max = (HEX_TILT_DEG * Math.PI) / 180;
    expect(hexRotation(0, { x: 0, y: 1 }).x).toBeCloseTo(-max, 6);
    expect(hexRotation(0, { x: 5, y: -5 }).x).toBeCloseTo(max, 6);
    expect(hexRotation(0, { x: 1, y: 0 }).y).toBeCloseTo(max, 6);
    expect(Math.abs(hexRotation(4, { x: 0, y: 0 }).y)).toBeLessThanOrEqual((18 * Math.PI) / 180 + 1e-9);
  });
});

describe('server render', () => {
  it('emits the still and no canvas', () => {
    const html = renderToString(
      createElement(Scene, {
        name: 'test',
        still: createElement('svg', { 'data-still': '' }),
        load: () => Promise.reject(new Error('never on the server')),
      }),
    );
    expect(html).toContain('data-rc-scene="test"');
    expect(html).toContain('data-still');
    expect(html).toContain('rc-scene-still');
    expect(html).not.toContain('<canvas');
    expect(html).not.toContain('data-live');
  });

  it('names the host when the scene stands for something', () => {
    const html = renderToString(createElement(HexMark, { label: 'RMH Capital' }));
    expect(html).toContain('role="img"');
    expect(html).toContain('aria-label="RMH Capital"');
    expect(html).toContain('rc-hex-still');
    expect(html).not.toContain('<canvas');
  });

  it('renders the arc still with the current station raised', () => {
    const html = renderToString(createElement(ArcRibbon, { current: 2 }));
    expect(html).toContain('rc-arc-still');
    expect((html.match(/<circle/g) ?? []).length).toBe(6);
    expect((html.match(/rc-arc-still-token/g) ?? []).length).toBe(5);
    expect(html).not.toContain('<canvas');
  });
});
