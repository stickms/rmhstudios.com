/**
 * The clinic's wall fixtures: a glazed cabinet and a dispenser with a sign. Each room gets one, on the plinth's wall and away
 * from the words, and the wall behind the plinth stays plain. All of it is built in a wall-local frame
 * (x out from the wall, y up, z along it), moved into place, and merged per material, so the whole set is a handful of
 * draw calls however many rooms there are.
 */
import {
  BoxGeometry,
  BufferGeometry,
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

type Parts = Map<Material, BufferGeometry[]>;
type Add = (material: Material, g: BufferGeometry) => void;

const box = (w: number, h: number, d: number, x: number, y: number, z: number) => new BoxGeometry(d, h, w).translate(x, y, z);
const rbox = (w: number, h: number, d: number, r: number, x: number, y: number, z: number) =>
  new RoundedBoxGeometry(d, h, w, 2, Math.min(r, w / 2 - 1e-4, h / 2 - 1e-4, d / 2 - 1e-4)).translate(x, y, z);
/** A cylinder standing along y, at depth x. */
const cylY = (r: number, h: number, x: number, y: number, z: number, seg = 14) => new CylinderGeometry(r, r, h, seg).translate(x, y, z);

interface Set {
  casework: MeshStandardMaterial;
  glass: MeshPhysicalMaterial;
  m: Mats;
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

/** Only the quiet two are used: a glazed cabinet and the dispenser with its sign. */
const TYPES = [cabinet, dispenser] as const;
/** Where the room's fixture stands along the hall, in metres from the plinth (negative is further on). */
const ZW = 0.9;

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
    // One calm fixture per room, a metre past the plinth's own span of wall. The wall behind each plinth, as the rest camera sees it, stays plain.
    TYPES[k % 2]!(add, set, -s * ZW);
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
