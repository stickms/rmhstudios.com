/**
 * The campus page's orbitable hall: one lazily imported three.js context.
 *
 * The hull is the real lofted surface from `lib/datacenter/hall-hull.ts` drawn as lines; inside it the cabinets are one
 * instanced mesh, the first `lit` of them (the committed share, in a fixed shuffle so it reads as scattered rows
 * filling up) in the campus accent and the rest dim; outside it one fibre line per carrier enters at the building's
 * edge. Everything is procedural; there is no asset. The page owns `yaw` and `pitch`: it writes them from drag and arrow
 * keys, and this effect adds the slow idle turn (0.04 rad/s) only while `auto` is true and the loop is running, which the
 * mount confines to the time the model is on screen and the tab is visible. The loop never rests while `auto` is on and
 * rests once the reader has taken the model, until the next input wakes it.
 */
import {
  BoxGeometry,
  BufferGeometry,
  Color,
  Float32BufferAttribute,
  InstancedMesh,
  LineBasicMaterial,
  LineSegments,
  MeshBasicMaterial,
  Object3D,
  PerspectiveCamera,
  Scene,
  WebGLRenderer,
} from 'three';
import type { EffectContext, WebglEffect } from '@/components/venture-fx/webgl/mount';
import { hallHull, type HallSpec } from '@/lib/datacenter/hall-hull';
import { RACK_PITCH_M, ROW_FILL, ROW_PITCH_M, type RackLayout } from '@/lib/datacenter/campus-model';

export interface HallParams {
  spec: HallSpec;
  layout: RackLayout;
  accent: string;
  carriers: number;
  /** Radians about the vertical axis. Written by the page and by the idle turn. */
  yaw: number;
  pitch: number;
  /** The idle turn runs while true. */
  auto: boolean;
}

export const IDLE_RATE = 0.04;

/** A small deterministic shuffle so the lit cabinets scatter the same way every visit. */
function order(n: number): number[] {
  const a = Array.from({ length: n }, (_, i) => i);
  let s = 2463534242;
  for (let i = n - 1; i > 0; i--) {
    s ^= s << 13;
    s ^= s >>> 17;
    s ^= s << 5;
    const j = (s >>> 0) % (i + 1);
    [a[i], a[j]] = [a[j]!, a[i]!];
  }
  return a;
}

export async function create(ctx: EffectContext<HallParams>): Promise<WebglEffect> {
  const { canvas, params } = ctx;
  const { spec, layout } = params;
  const renderer = new WebGLRenderer({ canvas, antialias: true, alpha: true, powerPreference: 'high-performance' });
  renderer.setClearColor(0x000000, 0);

  const scene = new Scene();
  const accent = new Color(params.accent);
  const grid = hallHull(spec);
  const [cx, cy, cz] = grid.centre;
  const floor = -spec.height / 2;

  // The hull: station rings and length lines from the loft's own tiers, drawn as segments.
  const pts: number[] = [];
  const seg = (a: number, b: number) => {
    for (const v of [a, b])
      pts.push(grid.positions[v * 3]! - cx, grid.positions[v * 3 + 1]! - cy, grid.positions[v * 3 + 2]! - cz);
  };
  const { stations, samples } = grid;
  for (let s = 1; s < stations - 1; s += 3)
    for (let r = 0; r < samples; r++) seg(s * samples + r, s * samples + ((r + 1) % samples));
  for (let r = 0; r < samples; r += 3)
    for (let s = 0; s < stations - 1; s++) seg(s * samples + r, (s + 1) * samples + r);
  const hullGeo = new BufferGeometry();
  hullGeo.setAttribute('position', new Float32BufferAttribute(pts, 3));
  const hullMat = new LineBasicMaterial({ color: 0xa7b8b9, transparent: true, opacity: 0.5 });
  scene.add(new LineSegments(hullGeo, hullMat));

  // The slab the hall stands on.
  const pad = 9;
  const slab = new BufferGeometry();
  const hx = spec.length / 2 + pad;
  const hz = spec.width / 2 + pad;
  slab.setAttribute(
    'position',
    new Float32BufferAttribute(
      [
        -hx,
        floor,
        -hz,
        hx,
        floor,
        -hz,
        hx,
        floor,
        -hz,
        hx,
        floor,
        hz,
        hx,
        floor,
        hz,
        -hx,
        floor,
        hz,
        -hx,
        floor,
        hz,
        -hx,
        floor,
        -hz,
      ],
      3,
    ),
  );
  const slabMat = new LineBasicMaterial({ color: 0x6b7f84, transparent: true, opacity: 0.8 });
  scene.add(new LineSegments(slab, slabMat));

  // Cabinets, lit to the committed share.
  const rackGeo = new BoxGeometry(RACK_PITCH_M * 0.78, 2.3, 1.1);
  const rackMat = new MeshBasicMaterial({ color: 0xffffff });
  const racks = new InstancedMesh(rackGeo, rackMat, layout.total);
  const dummy = new Object3D();
  const runLen = spec.length * ROW_FILL;
  const shuffled = order(layout.total);
  const litAt = new Set(shuffled.slice(0, layout.lit));
  const dim = new Color(0x34454b);
  let n = 0;
  for (let row = 0; row < layout.rows; row++) {
    const z = (row - (layout.rows - 1) / 2) * ROW_PITCH_M;
    for (let i = 0; i < layout.perRow; i++) {
      const x = -runLen / 2 + (i + 0.5) * (runLen / layout.perRow);
      dummy.position.set(x, floor + 1.15, z);
      dummy.updateMatrix();
      racks.setMatrixAt(n, dummy.matrix);
      racks.setColorAt(n, litAt.has(n) ? accent : dim);
      n++;
    }
  }
  racks.instanceMatrix.needsUpdate = true;
  if (racks.instanceColor) racks.instanceColor.needsUpdate = true;
  scene.add(racks);

  // Fibre: one line per carrier, from the edge of the plot to the building's end wall.
  const fibre: number[] = [];
  const count = Math.max(1, params.carriers);
  for (let i = 0; i < count; i++) {
    const u = count === 1 ? 0 : i / (count - 1) - 0.5;
    const zEnd = u * spec.width * 0.7;
    const zStart = u * (spec.width + 46);
    const xEnd = -spec.length / 2;
    const xBend = xEnd - 14;
    const xStart = xEnd - 40;
    fibre.push(
      xStart,
      floor + 0.05,
      zStart,
      xBend,
      floor + 0.05,
      zStart,
      xBend,
      floor + 0.05,
      zStart,
      xEnd,
      floor + 0.05,
      zEnd,
    );
  }
  const fibreGeo = new BufferGeometry();
  fibreGeo.setAttribute('position', new Float32BufferAttribute(fibre, 3));
  const fibreMat = new LineBasicMaterial({ color: accent });
  scene.add(new LineSegments(fibreGeo, fibreMat));

  const camera = new PerspectiveCamera(30, 1, 1, 600);
  let w = 1;
  let h = 1;
  // The camera is fitted to everything that is drawn: the plot (fibre entries 40 m beyond the end wall, the slab 9 m past
  // the hall) and the hall's height, as the box that holds them. The distance is the largest any turn of the model
  // needs, found by projecting the box's eight corners at 24 yaws, so the model keeps one size as it turns and never
  // leaves the frame; the margin is 8%. The pitch and the viewport change it, the yaw does not.
  const xMin = -spec.length / 2 - 40;
  const xMax = spec.length / 2 + pad;
  const zMax = spec.width / 2 + 23;
  const centreX = (xMin + xMax) / 2;
  const corners: Array<[number, number, number]> = [];
  for (const x of [xMin - centreX, xMax - centreX])
    for (const y of [-spec.height / 2, spec.height / 2])
      for (const z of [-zMax, zMax]) corners.push([x, y, z]);
  let fitKey = '';
  let fitD = 100;
  const fit = (pitch: number, aspect: number): number => {
    const key = `${pitch.toFixed(3)}:${aspect.toFixed(3)}`;
    if (key === fitKey) return fitD;
    const tanV = Math.tan((camera.fov * Math.PI) / 360);
    const tanH = tanV * aspect;
    const sp = Math.sin(pitch);
    const cp = Math.cos(pitch);
    let d = 0;
    for (let k = 0; k < 24; k++) {
      const yaw = (k / 24) * Math.PI * 2;
      const sy = Math.sin(yaw);
      const cy = Math.cos(yaw);
      for (const [x, y, z] of corners) {
        const along = x * sy * cp + y * sp + z * cy * cp;
        const rx = x * cy - z * sy;
        const ry = -x * sy * sp + y * cp - z * cy * sp;
        d = Math.max(d, along + Math.abs(rx) / (tanH * 0.92), along + Math.abs(ry) / (tanV * 0.92));
      }
    }
    fitKey = key;
    fitD = d;
    return d;
  };

  const place = () => {
    const aspect = w / h;
    camera.aspect = aspect;
    const d = fit(params.pitch, aspect);
    const cp = Math.cos(params.pitch);
    camera.position.set(
      centreX + Math.sin(params.yaw) * cp * d,
      Math.sin(params.pitch) * d,
      Math.cos(params.yaw) * cp * d,
    );
    camera.lookAt(centreX, 0, 0);
    camera.updateProjectionMatrix();
  };

  return {
    renderer,
    resize(width, height, pixelRatio) {
      w = width;
      h = height;
      renderer.setPixelRatio(pixelRatio);
      renderer.setSize(width, height, false);
      place();
    },
    frame(_time, dt) {
      if (params.auto) params.yaw += IDLE_RATE * dt;
      place();
      renderer.render(scene, camera);
      return params.auto;
    },
    dispose() {
      hullGeo.dispose();
      hullMat.dispose();
      slab.dispose();
      slabMat.dispose();
      rackGeo.dispose();
      rackMat.dispose();
      racks.dispose();
      fibreGeo.dispose();
      fibreMat.dispose();
    },
  };
}
