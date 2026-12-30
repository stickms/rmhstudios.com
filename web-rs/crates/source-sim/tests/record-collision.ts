/**
 * Writes tests/collision.txt for tests/collision_traces.rs: seeded brush worlds (BSP trees, hull
 * brushes, brush models, displacements, static props) and what the TypeScript's MapCollision
 * answers about them.
 *
 *   pnpm tsx web-rs/crates/source-sim/tests/record-collision.ts [worlds] [queries] [file]
 */
import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { emptyTrace } from '../../../../lib/tf2-game/core/types';
import type { Vec3 } from '../../../../lib/tf2-game/core/vec';
import type { BspFile } from '../../../../lib/tf2-game/formats/bsp';
import type { DisplacementSurface } from '../../../../lib/tf2-game/formats/displacement';
import { BspEntity } from '../../../../lib/tf2-game/formats/keyvalues';
import { boxPoints, convexHull, hullPlanes } from '../../../../lib/tf2-game/world/convex';
import { MapCollision, type BrushModelState } from '../../../../lib/tf2-game/world/map-collision';

const WORLDS = Number(process.argv[2] ?? 5);
const QUERIES = Number(process.argv[3] ?? 500);
const FILE = process.argv[4] ?? fileURLToPath(new URL('./collision.txt', import.meta.url));

let seed = 1;
const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
const range = (lo: number, hi: number) => lo + rnd() * (hi - lo);
const int = (n: number) => Math.floor(rnd() * n);
const pick = <T>(list: T[]): T => list[int(list.length)];
const chance = (p: number) => rnd() < p;
const v = (x: number, y: number, z: number): Vec3 => ({ x, y, z });
const xyz = (a: Vec3) => `${a.x} ${a.y} ${a.z}`;
const f = Math.fround;

const out: string[] = [];
const line = (...parts: Array<string | number>) => out.push(parts.join(' '));

const CONTENTS = [1, 1, 1, 1, 2, 8, 0x10000, 0x20, 0x20000000, 0x800, 0x80];
const MASKS = [0x201400b, 0x201000b, 0x46004003, 0x4030, 0xffffffff, 1, 0x200400b | 0x800];

/** Euler angles: mostly none or a right angle, sometimes anything. */
const angles = (): Vec3 => {
  if (chance(0.3)) return v(0, 0, 0);
  if (chance(0.3)) return v(0, pick([90, 180, 270, -90, 45]), 0);
  return v(range(-90, 90), range(-720, 720), chance(0.5) ? 0 : range(-180, 180));
};

/** Points of a convex lump about a centre, some corners knocked off or in. */
function lump(c: Vec3, r: number): number[] {
  const pts: number[] = [];
  if (chance(0.5)) {
    const n = 5 + int(10);
    for (let i = 0; i < n; i++)
      pts.push(f(c.x + range(-r, r)), f(c.y + range(-r, r)), f(c.z + range(-r, r)));
  } else {
    const h = v(range(8, r), range(8, r), range(8, r));
    const box = boxPoints(v(-h.x, -h.y, -h.z), h);
    const yaw = range(0, Math.PI);
    const tilt = chance(0.5) ? range(-0.6, 0.6) : 0;
    for (let i = 0; i < 24; i += 3) {
      const x = box[i];
      const y = box[i + 1];
      const z = box[i + 2] + x * tilt;
      pts.push(
        f(c.x + x * Math.cos(yaw) - y * Math.sin(yaw)),
        f(c.y + x * Math.sin(yaw) + y * Math.cos(yaw)),
        f(c.z + z),
      );
    }
  }
  return pts;
}

interface Box {
  mins: Vec3;
  maxs: Vec3;
}

function world(index: number) {
  seed = 1000 + index * 7919;
  line('world', index);
  const planes: number[][] = [];
  const sides: number[][] = [];
  const brushes: number[][] = [];
  const boxes: Box[] = [];
  const addPlane = (nx: number, ny: number, nz: number, d: number) => {
    const [x, y, z] = [f(nx), f(ny), f(nz)];
    // Now and then an axial type on a plane that is not: the loader must not trust it.
    const type = x === 1 ? 0 : y === 1 ? 1 : z === 1 ? 2 : chance(0.1) ? int(3) : 3 + int(3);
    planes.push([x, y, z, f(d), type]);
    return planes.length - 1;
  };
  const addBrush = (planeSet: number[][], contents: number, box: Box) => {
    const first = sides.length;
    for (const [nx, ny, nz, d, bevel] of planeSet)
      sides.push([addPlane(nx, ny, nz, d), chance(0.1) ? -1 : int(3), bevel]);
    brushes.push([first, planeSet.length, contents]);
    boxes.push(box);
    return brushes.length - 1;
  };
  const boxBrush = (mins: Vec3, maxs: Vec3, contents: number) =>
    addBrush(
      [
        [1, 0, 0, maxs.x, 0],
        [-1, 0, 0, -mins.x, 0],
        [0, 1, 0, maxs.y, 0],
        [0, -1, 0, -mins.y, 0],
        [0, 0, 1, maxs.z, 0],
        [0, 0, -1, -mins.z, 0],
      ],
      contents,
      { mins, maxs },
    );
  const hullBrush = (c: Vec3, r: number, contents: number) => {
    const hull = convexHull(lump(c, r));
    if (!hull)
      return boxBrush(v(c.x - 32, c.y - 32, c.z - 32), v(c.x + 32, c.y + 32, c.z + 32), contents);
    const ps = hullPlanes(hull);
    const rows: number[][] = [];
    for (let i = 0; i < ps.count; i++)
      rows.push([...ps.planes.subarray(i * 4, i * 4 + 4), ps.bevel[i]]);
    return addBrush(rows, contents, {
      mins: v(c.x - r, c.y - r, c.z - r),
      maxs: v(c.x + r, c.y + r, c.z + r),
    });
  };
  const somewhere = () =>
    v(Math.round(range(-900, 900)), Math.round(range(-900, 900)), Math.round(range(-100, 400)));

  const solid: number[] = [boxBrush(v(-1024, -1024, -256), v(1024, 1024, -128), 1)];
  for (let i = 0; i < 36; i++) {
    const c = somewhere();
    const contents = pick(CONTENTS);
    if (chance(0.45)) solid.push(hullBrush(c, range(40, 200), contents));
    else
      solid.push(
        boxBrush(
          c,
          v(
            c.x + Math.round(range(8, 300)),
            c.y + Math.round(range(8, 300)),
            c.z + Math.round(range(8, 200)),
          ),
          contents,
        ),
      );
  }

  // The world's tree.
  const nodes: number[][] = [];
  const leafs: number[][] = [];
  const leafBrushes: number[] = [];
  const leaf = (list: number[]) => {
    leafs.push([leafBrushes.length, list.length]);
    leafBrushes.push(...list);
    return -leafs.length;
  };
  const tree = (list: number[], depth: number): number => {
    if (depth === 0 || list.length === 0 || (depth < 4 && chance(0.15))) return leaf(list);
    let n: number[];
    if (chance(0.7))
      n = [
        [1, 0, 0],
        [0, 1, 0],
        [0, 0, 1],
      ][int(3)];
    else {
      const a = [range(-1, 1), range(-1, 1), range(-1, 1)];
      const l = Math.hypot(a[0], a[1], a[2]);
      n = a.map((c) => f(c / l));
    }
    const d = Math.round(range(-400, 400));
    const node = nodes.length;
    nodes.push([addPlane(n[0], n[1], n[2], d), 0, 0]);
    const reach = (b: Box, side: number) => {
      let m = -Infinity;
      for (let i = 0; i < 8; i++) {
        const p = [
          i & 1 ? b.maxs.x : b.mins.x,
          i & 2 ? b.maxs.y : b.mins.y,
          i & 4 ? b.maxs.z : b.mins.z,
        ];
        m = Math.max(m, side * (n[0] * p[0] + n[1] * p[1] + n[2] * p[2] - d));
      }
      return m > -2;
    };
    nodes[node][1] = tree(
      list.filter((b) => reach(boxes[b], 1)),
      depth - 1,
    );
    nodes[node][2] = tree(
      list.filter((b) => reach(boxes[b], -1)),
      depth - 1,
    );
    return node;
  };
  const heads = [tree(solid, 5)];

  // Brush models, each about its own origin.
  const CLASSES = [
    'func_door',
    'func_brush',
    'trigger_multiple',
    'func_respawnroomvisualizer',
    'func_wall',
    'FUNC_ROTATING',
    'func_illusionary',
  ];
  const entities: Array<Array<[string, string]>> = [[['classname', 'worldspawn']]];
  const models: Array<{ mins: Vec3; maxs: Vec3; head: number }> = [
    { mins: v(-2048, -2048, -2048), maxs: v(2048, 2048, 2048), head: heads[0] },
  ];
  for (let m = 1; m <= 7; m++) {
    const list: number[] = [];
    const n = 1 + int(3);
    for (let i = 0; i < n; i++) {
      const c = v(
        Math.round(range(-80, 80)),
        Math.round(range(-80, 80)),
        Math.round(range(-40, 120)),
      );
      if (chance(0.3)) list.push(hullBrush(c, range(20, 80), pick(CONTENTS)));
      else
        list.push(
          boxBrush(
            c,
            v(
              c.x + Math.round(range(8, 120)),
              c.y + Math.round(range(8, 120)),
              c.z + Math.round(range(8, 120)),
            ),
            pick(CONTENTS),
          ),
        );
    }
    let head: number;
    if (list.length > 1 && chance(0.5)) {
      head = nodes.length;
      nodes.push([addPlane(1, 0, 0, 0), 0, 0]);
      nodes[head][1] = leaf(list);
      nodes[head][2] = leaf([...list].reverse());
    } else head = leaf(list);
    const mins = v(
      Math.min(...list.map((b) => boxes[b].mins.x)),
      Math.min(...list.map((b) => boxes[b].mins.y)),
      Math.min(...list.map((b) => boxes[b].mins.z)),
    );
    const maxs = v(
      Math.max(...list.map((b) => boxes[b].maxs.x)),
      Math.max(...list.map((b) => boxes[b].maxs.y)),
      Math.max(...list.map((b) => boxes[b].maxs.z)),
    );
    models.push({ mins, maxs, head });
    const props: Array<[string, string]> = [
      ['classname', pick(CLASSES)],
      ['model', `*${m}`],
    ];
    if (chance(0.8))
      props.push(['origin', `${int(1200) - 600}  ${range(-600, 600)} ${int(300) - 50}`]);
    if (chance(0.3)) props.push(['Solidity', pick(['0', '1', '2'])]);
    entities.push(props);
  }

  // Displacements: bumpy grids, any way up.
  const displacements: Array<DisplacementSurface | null> = [null];
  for (let k = 0; k < 4; k++) {
    const size = 5;
    const o = somewhere();
    const u = v(range(100, 300), range(-40, 40), k % 2 ? range(-150, 150) : 0);
    const w =
      k === 3
        ? v(range(-30, 30), range(-30, 30), 250)
        : v(range(-40, 40), range(100, 300), range(-60, 60));
    const positions = new Float32Array(size * size * 3);
    for (let i = 0; i < size; i++)
      for (let j = 0; j < size; j++) {
        const p = (i * size + j) * 3;
        const [a, b] = [i / (size - 1), j / (size - 1)];
        positions[p] = o.x + u.x * a + w.x * b + range(-12, 12);
        positions[p + 1] = o.y + u.y * a + w.y * b + range(-12, 12);
        positions[p + 2] = o.z + u.z * a + w.z * b + (k === 0 ? 0 : range(-24, 24));
      }
    const indices: number[] = [];
    for (let i = 0; i < size - 1; i++)
      for (let j = 0; j < size - 1; j++) {
        const n = i * size + j;
        if (n % 2 === 1) indices.push(n, n + size, n + 1, n + 1, n + size, n + size + 1);
        else indices.push(n, n + size, n + size + 1, n, n + size + 1, n + 1);
      }
    displacements.push({
      positions,
      indices: Uint16Array.from(indices),
      flags: pick([0, 0, 4, 8]),
      contents: pick([0, 1, 1, 8]),
      texInfo: pick([-1, 0, 1, 2]),
    } as unknown as DisplacementSurface);
  }

  const texInfo = [
    { flags: 0, texData: 0 },
    { flags: 0x80, texData: 1 },
    { flags: 0x404, texData: 9 },
  ];
  const texData = [{ name: 'DEV/MEASURE' }, { name: 'TOOLS/CLIP' }];

  line('planes', planes.length);
  for (const p of planes) line(...p);
  line('sides', sides.length);
  for (const s of sides) line(...s);
  line('brushes', brushes.length);
  for (const b of brushes) line(...b);
  line('nodes', nodes.length);
  for (const n of nodes) line(...n);
  line('leafs', leafs.length);
  for (const l of leafs) line(...l);
  line('leafbrushes', leafBrushes.length, ...leafBrushes);
  line('texinfo', texInfo.length);
  for (const t of texInfo) line(t.flags, t.texData);
  line('texdata', texData.length, ...texData.map((t) => t.name));
  line('models', models.length);
  for (const m of models) line(xyz(m.mins), xyz(m.maxs), m.head);
  line('entities', entities.length);
  for (const e of entities) line(e.length, ...e.flat().map((s) => s.replaceAll(' ', '~')));
  line('displacements', displacements.length);
  for (const d of displacements) {
    if (!d) line(0);
    else
      line(
        1,
        d.flags,
        d.contents,
        d.texInfo,
        d.positions.length,
        ...d.positions,
        d.indices.length,
        ...d.indices,
      );
  }

  const bsp = {
    planes: {
      count: planes.length,
      normal: Float32Array.from(planes.flatMap((p) => p.slice(0, 3))),
      dist: Float32Array.from(planes.map((p) => p[3])),
      type: Int32Array.from(planes.map((p) => p[4])),
    },
    nodes: {
      count: nodes.length,
      planeNum: Int32Array.from(nodes.map((n) => n[0])),
      children: Int32Array.from(nodes.flatMap((n) => [n[1], n[2]])),
    },
    leafs: {
      count: leafs.length,
      firstLeafBrush: Uint16Array.from(leafs.map((l) => l[0])),
      numLeafBrushes: Uint16Array.from(leafs.map((l) => l[1])),
    },
    leafBrushes: Uint16Array.from(leafBrushes),
    brushes: {
      count: brushes.length,
      firstSide: Int32Array.from(brushes.map((b) => b[0])),
      numSides: Int32Array.from(brushes.map((b) => b[1])),
      contents: Int32Array.from(brushes.map((b) => b[2])),
    },
    brushSides: {
      count: sides.length,
      planeNum: Uint16Array.from(sides.map((s) => s[0])),
      texInfo: Int16Array.from(sides.map((s) => s[1])),
      bevel: Int16Array.from(sides.map((s) => s[2])),
    },
    texInfo,
    texData,
    models: models.map((m) => ({
      mins: m.mins,
      maxs: m.maxs,
      origin: v(0, 0, 0),
      headNode: m.head,
    })),
    entities: entities.map((e) => new BspEntity(e)),
  } as unknown as BspFile;
  const col = new MapCollision(bsp, { displacements });

  // Static props.
  const propCentres: Vec3[] = [];
  const hulls = [lump(v(0, 0, 40), 48), lump(v(0, 0, 20), 24), lump(v(30, 0, 10), 64)].map((h) =>
    Float32Array.from(h),
  );
  for (let i = 0; i < 24; i++) {
    const solidType = pick([6, 6, 6, 6, 2, 0]);
    const set = chance(0.1) ? [] : chance(0.3) ? [hulls[int(3)], hulls[int(3)]] : [hulls[int(3)]];
    const origin = somewhere();
    const a = angles();
    const box = chance(0.85)
      ? {
          mins: v(-range(4, 40), -range(4, 40), 0),
          maxs: v(range(4, 40), range(4, 40), range(8, 90)),
        }
      : null;
    const contents = chance(0.2) ? pick([8, 0x10000, 2]) : undefined;
    const surfaceName = pick(['wood', 'metal', '']);
    const id = col.addStaticProp(set, origin, a, solidType, { ...box, contents, surfaceName });
    if (id >= 0) propCentres.push(origin);
    line(
      'prop',
      solidType,
      set.length,
      ...set.flatMap((h) => [h.length, ...h]),
      xyz(origin),
      xyz(a),
      box ? `1 ${xyz(box.mins)} ${xyz(box.maxs)}` : '0',
      contents ?? -1,
      surfaceName || '-',
      id,
    );
  }

  // Queries.
  const centre = (b: Box) =>
    v((b.mins.x + b.maxs.x) / 2, (b.mins.y + b.maxs.y) / 2, (b.mins.z + b.maxs.z) / 2);
  const modelCentre = (m: number) => {
    const o = v(0, 0, 0);
    col.getModelTransform(m, o, v(0, 0, 0));
    const c = centre(models[m]);
    return v(c.x + o.x, c.y + o.y, c.z + o.z);
  };
  const interesting = (): Vec3 => {
    const k = rnd();
    let c: Vec3;
    if (k < 0.3) c = centre(boxes[pick(solid)]);
    else if (k < 0.55) c = modelCentre(1 + int(models.length - 1));
    else if (k < 0.65 && propCentres.length) c = pick(propCentres);
    else if (k < 0.8) {
      const d = displacements[1 + int(displacements.length - 1)]!;
      const i = int(d.positions.length / 3) * 3;
      c = v(d.positions[i], d.positions[i + 1], d.positions[i + 2]);
    } else c = somewhere();
    const s = pick([2, 30, 150, 500]);
    return v(c.x + range(-s, s), c.y + range(-s, s), c.z + range(-s, s));
  };
  const HULLS: Array<[Vec3, Vec3]> = [
    [v(0, 0, 0), v(0, 0, 0)],
    [v(0, 0, 0), v(0, 0, 0)],
    [v(-24, -24, 0), v(24, 24, 82)],
    [v(-24, -24, 0), v(24, 24, 62)],
    [v(-1, -1, -1), v(1, 1, 1)],
    [v(-80, -16, -3), v(12, 40, 90)],
  ];
  const ray = (): [Vec3, Vec3] => {
    const a = interesting();
    const k = rnd();
    if (k < 0.08) return [a, { ...a }];
    if (k < 0.2) return [a, v(a.x, a.y, a.z - range(1, 600))];
    if (k < 0.3) return [a, v(a.x + range(-600, 600), a.y, a.z)];
    if (k < 0.35) return [a, v(a.x + range(-1, 1), a.y + range(-1, 1), a.z + range(-1, 1))];
    return [a, interesting()];
  };
  const tr = emptyTrace();
  const result = () =>
    [
      tr.fraction,
      xyz(tr.endPos),
      xyz(tr.plane.normal),
      tr.plane.dist,
      Number(tr.startSolid),
      Number(tr.allSolid),
      tr.contents >>> 0,
      tr.surfaceFlags,
      tr.surfaceName || '-',
      tr.entity,
    ].join(' ');

  let saved: BrushModelState | null = null;
  for (let q = 0; q < QUERIES; q++) {
    if (chance(0.12)) {
      const m = int(models.length + 1); // one past the end is a model there is not
      const kind = int(8);
      if (kind <= 2) {
        const o = somewhere();
        const a = angles();
        col.setModelTransform(m, o, a);
        line('move', m, xyz(o), xyz(a));
      } else if (kind === 3) {
        const s = chance(0.7);
        col.setModelSolid(m, s);
        line('solid', m, Number(s));
      } else if (kind === 4) {
        const c = chance(0.4) ? null : pick([0, 0x800, 0x1000, 1, 0x20]);
        col.setModelContents(m, c);
        line('contents', m, c ?? -1);
      } else if (kind === 5) {
        const e = pick([0, 7, 42]);
        col.setModelEntity(m, e);
        line('entity', m, e);
      } else if (kind === 6) {
        saved = col.captureModelState();
        line('capture');
      } else if (saved) {
        col.restoreModelState(saved);
        line('restore');
      }
    }
    const [a, b] = ray();
    const [mins, maxs] = pick(HULLS);
    const mask = pick(MASKS);
    const kind = rnd();
    const m = 1 + int(models.length - 1);
    if (kind < 0.8) {
      const skip = chance(0.15) ? pick([7, 42]) : -2;
      const filter = skip === -2 ? null : (id: number) => id !== skip;
      if (mins.x === 0 && maxs.x === 0 && chance(0.7)) {
        col.traceLine(a, b, mask, filter, tr);
        line('line', xyz(a), xyz(b), mask, skip, result());
      } else {
        col.traceHull(a, b, mins, maxs, mask, filter, tr);
        line('hull', xyz(a), xyz(b), xyz(mins), xyz(maxs), mask, skip, result());
      }
    } else if (kind < 0.85) {
      const which = int(models.length);
      col.traceModel(which, a, b, mins, maxs, mask, tr);
      line('model', which, xyz(a), xyz(b), xyz(mins), xyz(maxs), mask, result());
    } else if (kind < 0.9) {
      line('point', xyz(a), col.pointContents(a) >>> 0);
    } else if (kind < 0.95) {
      const c = chance(0.7) ? modelCentre(m) : a;
      const s = pick([1, 20, 100]);
      const p = v(c.x + range(-s, s), c.y + range(-s, s), c.z + range(-s, s));
      line('inmodel', m, xyz(p), Number(col.pointInModel(m, p)));
    } else {
      const c = modelCentre(m);
      const s = pick([20, 100, 300]);
      const lo = v(c.x + range(-s, s), c.y + range(-s, s), c.z + range(-s, s));
      const hi = v(lo.x + range(1, 90), lo.y + range(1, 90), lo.z + range(1, 90));
      line('touch', m, xyz(lo), xyz(hi), Number(col.boxTouchesModel(m, lo, hi)));
    }
  }
}

for (let i = 0; i < WORLDS; i++) world(i);

// Hulls on their own: points in, planes out.
seed = 77;
for (let i = 0; i < 60; i++) {
  const pts = lump(v(range(-500, 500), range(-500, 500), range(-500, 500)), range(1, 200));
  if (chance(0.3)) pts.push(...pts.slice(0, 3), pts[0] + 0.0005, pts[1], pts[2]);
  if (i % 11 === 0) for (let k = 2; k < pts.length; k += 3) pts[k] = 8; // flat
  const hull = convexHull(pts);
  const ps = hull ? hullPlanes(hull) : null;
  line('convex', pts.length, ...pts);
  if (!hull || !ps) line('none');
  else
    line(
      'planes',
      hull.points.length,
      ...hull.points,
      hull.triangles.length,
      ...hull.triangles,
      ps.count,
      ...ps.planes,
      ...ps.bevel,
    );
}

writeFileSync(FILE, `${out.join('\n')}\n`);
console.log(`${out.length} lines to ${FILE}`);
