/**
 * The clinic's wall fixtures: a tray rail, a glazed cabinet, a monitor on an arm and a dispenser with a sign. Each room gets
 * two, on the plinth's wall and away from the words, in the gaps between ribs. All of it is built in a wall-local frame
 * (x out from the wall, y up, z along it), moved into place, and merged per material, so the whole set is a handful of
 * draw calls however many rooms there are.
 */
import {
  BoxGeometry,
  BufferGeometry,
  Color,
  CylinderGeometry,
  DoubleSide,
  Group,
  Matrix4,
  Mesh,
  MeshPhysicalMaterial,
  MeshStandardMaterial,
  type Material,
} from 'three';
import { RoundedBoxGeometry } from 'three/examples/jsm/geometries/RoundedBoxGeometry.js';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import { ROOM_SPACING } from '../rooms';
import type { Mats } from './kit';
import { monitorFace } from './textures';

type Parts = Map<Material, BufferGeometry[]>;
type Add = (material: Material, g: BufferGeometry) => void;

const box = (w: number, h: number, d: number, x: number, y: number, z: number) => new BoxGeometry(d, h, w).translate(x, y, z);
const rbox = (w: number, h: number, d: number, r: number, x: number, y: number, z: number) =>
  new RoundedBoxGeometry(d, h, w, 2, Math.min(r, w / 2 - 1e-4, h / 2 - 1e-4, d / 2 - 1e-4)).translate(x, y, z);
/** A cylinder standing along y, at depth x. */
const cylY = (r: number, h: number, x: number, y: number, z: number, seg = 14) => new CylinderGeometry(r, r, h, seg).translate(x, y, z);
/** A cylinder lying along the wall (z). */
const cylZ = (r: number, len: number, x: number, y: number, z: number, seg = 14) => new CylinderGeometry(r, r, len, seg).rotateX(Math.PI / 2).translate(x, y, z);

interface Set {
  casework: MeshStandardMaterial;
  glass: MeshPhysicalMaterial;
  screen: MeshStandardMaterial;
  m: Mats;
}

/** A rail of instrument trays: a slotted rail, hangers, and a shelf with three open trays and what is in them. */
function trayRail(a: Add, s: Set, zc: number) {
  const { m, casework } = s;
  a(m.aluminium, box(2.1, 0.05, 0.02, 0.012, 0.7, zc));
  for (const dz of [-0.9, -0.3, 0.3, 0.9]) a(m.titanium, box(0.03, 0.2, 0.014, 0.02, 0.62, zc + dz));
  for (let i = 0; i < 6; i++) {
    const dz = -0.8 + i * 0.32;
    a(m.titanium, box(0.012, 0.22 - (i % 3) * 0.05, 0.012, 0.045, 0.58 - (i % 3) * 0.025, zc + dz));
    a(m.graphite, box(0.026, 0.05, 0.02, 0.045, 0.45 - (i % 3) * 0.05, zc + dz));
  }
  // shelf
  a(m.satin, box(2.0, 0.025, 0.24, 0.12, 0.12, zc));
  a(m.aluminium, box(2.0, 0.08, 0.012, 0.012, 0.14, zc));
  for (const dz of [-0.95, 0, 0.95]) a(m.aluminium, box(0.03, 0.1, 0.2, 0.11, 0.07, zc + dz));
  for (let t = 0; t < 3; t++) {
    const z0 = zc - 0.66 + t * 0.66;
    a(casework, box(0.58, 0.012, 0.2, 0.12, 0.1375, z0));
    a(casework, box(0.58, 0.045, 0.01, 0.025, 0.16, z0));
    a(casework, box(0.58, 0.045, 0.01, 0.215, 0.16, z0));
    a(casework, box(0.012, 0.045, 0.2, 0.12, 0.16, z0 - 0.29));
    a(casework, box(0.012, 0.045, 0.2, 0.12, 0.16, z0 + 0.29));
    if (t === 0) {
      for (let v = 0; v < 6; v++) a(m.tealDim, cylZ(0.011, 0.07, 0.12, 0.17, z0 - 0.22 + v * 0.085));
      for (let v = 0; v < 3; v++) a(m.graphite, box(0.05, 0.02, 0.05, 0.06, 0.18, z0 - 0.2 + v * 0.2));
    } else if (t === 1) {
      a(m.graphite, rbox(0.36, 0.03, 0.12, 0.006, 0.12, 0.17, z0));
      a(m.titanium, cylZ(0.006, 0.34, 0.12, 0.196, z0));
    } else {
      for (let v = 0; v < 4; v++) a(m.polymer, rbox(0.1, 0.04, 0.08, 0.008, 0.12, 0.18, z0 - 0.19 + v * 0.125));
    }
  }
}

/** A glazed cabinet: a carcass, a back panel, three shelves of bottles and cases, a glass door and a handle. */
function cabinet(a: Add, s: Set, zc: number) {
  const { m, casework, glass } = s;
  const W = 1.1;
  const Ht = 1.4;
  const D = 0.3;
  const y0 = -0.1;
  const yc = y0 + Ht / 2;
  a(casework, rbox(0.04, Ht, D, 0.006, D / 2, yc, zc - W / 2 + 0.02));
  a(casework, rbox(0.04, Ht, D, 0.006, D / 2, yc, zc + W / 2 - 0.02));
  a(casework, rbox(W, 0.04, D, 0.006, D / 2, y0 + 0.02, zc));
  a(casework, rbox(W, 0.04, D, 0.006, D / 2, y0 + Ht - 0.02, zc));
  a(m.satin, box(W - 0.08, Ht - 0.08, 0.01, 0.005, yc, zc));
  a(m.satin, box(W, 0.012, 0.03, D - 0.015, y0 + Ht + 0.006, zc));
  for (let i = 1; i <= 3; i++) {
    const y = y0 + (Ht * i) / 4;
    a(m.aluminium, box(W - 0.08, 0.012, D - 0.04, D / 2 - 0.015, y, zc));
    // contents: bottles, a row of boxes, a lying case
    const row = i % 3;
    for (let b = 0; b < 6; b++) {
      const z = zc - 0.4 + b * 0.16;
      if (row === 1) {
        a(m.polymer, cylY(0.034, 0.13, 0.11, y + 0.07, z, 16));
        a(m.graphite, cylY(0.02, 0.025, 0.11, y + 0.1425, z, 12));
      } else if (row === 2) a(m.polymer, rbox(0.12, 0.09, 0.1, 0.008, 0.12, y + 0.051, z));
      else if (b % 2 === 0) a(m.tealDim, cylY(0.028, 0.11, 0.11, y + 0.061, z, 14));
      else a(m.rubber, rbox(0.1, 0.06, 0.12, 0.008, 0.12, y + 0.036, z));
    }
  }
  a(m.teal, box(W - 0.2, 0.006, 0.01, 0.05, y0 + Ht - 0.05, zc));
  a(glass, box(W - 0.08, Ht - 0.08, 0.006, D - 0.004, yc, zc));
  a(m.titanium, box(0.02, 0.4, 0.024, D + 0.012, yc, zc + W / 2 - 0.09));
  for (const sy of [-1, 1]) a(m.titanium, box(0.03, 0.02, 0.018, D + 0.002, yc + sy * (Ht / 2 - 0.07), zc + W / 2 - 0.07));
}

/** A monitor on a wall arm, its face a dim teal trace. */
function monitor(a: Add, s: Set, zc: number) {
  const { m, screen } = s;
  a(m.aluminium, rbox(0.14, 0.24, 0.02, 0.006, 0.01, 0.62, zc));
  a(m.titanium, cylZ(0.014, 0.04, 0.04, 0.62, zc, 18));
  a(m.titanium, box(0.03, 0.03, 0.12, 0.08, 0.62, zc));
  a(m.graphite, cylY(0.022, 0.05, 0.14, 0.62, zc, 18));
  a(m.graphite, rbox(0.82, 0.52, 0.045, 0.012, 0.19, 0.62, zc));
  a(screen, box(0.75, 0.45, 0.003, 0.2145, 0.62, zc));
  a(m.titanium, box(0.82, 0.008, 0.012, 0.19, 0.345, zc));
  a(m.teal, box(0.02, 0.006, 0.004, 0.2145, 0.375, zc + 0.36));
}

/** A hand-hygiene dispenser with its drip tray, a glove-box rack, and a backlit sign. */
function dispenser(a: Add, s: Set, zc: number) {
  const { m, casework } = s;
  a(casework, rbox(0.2, 0.3, 0.1, 0.02, 0.05, 0.2, zc - 0.5));
  a(m.titanium, rbox(0.1, 0.03, 0.05, 0.01, 0.11, 0.1, zc - 0.5));
  a(m.satin, box(0.2, 0.02, 0.08, 0.12, 0.02, zc - 0.5));
  a(m.teal, box(0.02, 0.012, 0.004, 0.101, 0.3, zc - 0.5 + 0.06));
  a(m.aluminium, box(0.52, 0.02, 0.1, 0.05, 0.0, zc + 0.1));
  for (let i = 0; i < 3; i++) {
    a(casework, rbox(0.16, 0.12, 0.09, 0.01, 0.05, 0.075, zc - 0.07 + i * 0.17));
    a(m.graphite, box(0.1, 0.03, 0.002, 0.096, 0.09, zc - 0.07 + i * 0.17));
  }
  a(m.aluminium, rbox(0.7, 0.26, 0.018, 0.006, 0.012, 0.95, zc));
  a(m.graphite, box(0.64, 0.2, 0.004, 0.022, 0.95, zc));
  a(m.teal, box(0.34, 0.016, 0.004, 0.026, 0.98, zc - 0.08));
  a(m.tealDim, box(0.2, 0.008, 0.004, 0.026, 0.93, zc - 0.15));
  for (let i = 0; i < 3; i++) a(m.teal, box(0.02, 0.02, 0.004, 0.026, 0.95, zc + 0.2 + i * 0.035));
}

const TYPES = [trayRail, cabinet, monitor, dispenser] as const;

/** Builds every room's fixtures as a few merged meshes. `side(k)` is the side of room k's plinth: 1 is +x. */
export function buildFixtures(m: Mats, rooms: number, half: number, side: (k: number) => number, keep: <T extends { dispose(): void }>(x: T) => T): Group {
  const set: Set = {
    casework: keep(new MeshStandardMaterial({ color: '#e6eaec', roughness: 0.5 })),
    glass: keep(
      new MeshPhysicalMaterial({
        color: '#dbeef0',
        metalness: 0,
        roughness: 0.04,
        transparent: true,
        opacity: 0.16,
        clearcoat: 1,
        clearcoatRoughness: 0.02,
        depthWrite: false,
        side: DoubleSide,
      }),
    ),
    screen: keep(
      new MeshStandardMaterial({ color: '#000000', emissive: new Color('#ffffff'), emissiveMap: keep(monitorFace()), emissiveIntensity: 0.5, roughness: 0.3 }),
    ),
    m,
  };
  const parts: Parts = new Map();
  const place = new Matrix4();
  for (let k = 0; k < rooms; k++) {
    const s = side(k);
    const centre = -k * ROOM_SPACING;
    place.makeRotationY(s > 0 ? Math.PI : 0).setPosition(s * half, 0, centre);
    const add: Add = (material, g) => {
      const flat = g.index ? g.toNonIndexed() : g;
      if (flat !== g) g.dispose();
      g = flat;
      g.applyMatrix4(place);
      const list = parts.get(material) ?? [];
      list.push(g);
      parts.set(material, list);
    };
    // Two per room, one nearer the viewer and one beyond the plinth, in the mid-gaps between ribs.
    TYPES[k % 4]!(add, set, 1.5);
    TYPES[(k + 2 + (k % 2)) % 4]!(add, set, -1.5);
  }
  const group = new Group();
  for (const [material, list] of parts) {
    const merged = mergeGeometries(list, false);
    list.forEach((g) => g.dispose());
    if (!merged) continue;
    keep(merged);
    const mesh = new Mesh(merged, material);
    if (material === set.glass) mesh.renderOrder = 2;
    group.add(mesh);
  }
  return group;
}
