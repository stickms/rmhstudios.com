import { describe, expect, it } from 'vitest';
import { MASK_SOLID } from '../../tf2-game/core/constants';
import { emptyTrace } from '../../tf2-game/core/types';
import { decompressVis, findLeaf, visTest, type BspFile } from '../../tf2-game/formats/bsp';
import { MapCollision } from '../../tf2-game/world/map-collision';
import { HARMONIC_MATERIAL_LOOKUP } from '../assets';
import { h1WhiteoutSource } from '../levels/h1_whiteout';
import { box, compileLevel, room, v3, type LevelSource } from './index';

const level = (world: LevelSource['world'], extra: Partial<LevelSource> = {}): LevelSource => ({
  id: 'cull_test',
  title: 'Cull test',
  world,
  entities: [{ classname: 'info_player_start', origin: v3(10, 10, 10) }],
  ...extra,
});

/** Floor slab with a pillar standing on it. */
const pillarWorld = () => [
  box(v3(0, 0, -16), v3(512, 512, 0), 'concrete'),
  box(v3(200, 200, 0), v3(264, 264, 128), 'concrete'),
];

const upFaces = (bsp: BspFile) =>
  bsp.faces.filter((f) => bsp.planes.normal[f.planeNum * 3 + 2] === 1);

describe('hidden-face removal', () => {
  it('drops the pillar bottom (a face buried against the floor)', () => {
    const off = compileLevel(level(pillarWorld()), { cull: 'off' });
    const on = compileLevel(level(pillarWorld()));
    expect(off.stats.faces).toBe(12);
    expect(on.stats.faces).toBe(11);
    expect(on.stats.facesBefore).toBe(12);
    // The floor top stays whole by default (a ring of strips would add faces).
    expect(
      upFaces(on.bsp)
        .map((f) => f.area)
        .sort((a, b) => a - b),
    ).toEqual([64 * 64, 512 * 512]);
  });

  it('split mode also cuts the covered area out of the floor top', () => {
    const split = compileLevel(level(pillarWorld()), { cull: 'split' });
    const floor = upFaces(split.bsp).filter((f) => f.area !== 64 * 64);
    expect(floor.length).toBeGreaterThan(1);
    expect(floor.reduce((a, f) => a + f.area, 0)).toBeCloseTo(512 * 512 - 64 * 64, 3);
  });

  it('covered mode never trims; trim cuts a side to its one visible piece', () => {
    const w = [
      box(v3(0, 0, -16), v3(512, 512, 0), 'concrete'),
      box(v3(0, 0, 0), v3(512, 32, 128), 'concrete'),
    ];
    const covered = compileLevel(level(w), { cull: 'covered' });
    const trim = compileLevel(level(w), { cull: 'trim' });
    expect(covered.stats.faces).toBe(11);
    expect(trim.stats.faces).toBe(11);
    const area = (b: BspFile): number =>
      upFaces(b)
        .filter((f) => f.area > 512 * 400)
        .reduce((a, f) => a + f.area, 0);
    expect(area(covered.bsp)).toBeCloseTo(512 * 512, 3);
    expect(area(trim.bsp)).toBeCloseTo(512 * 480, 3);
  });

  it('keeps a face seen through a window, water or a playerclip brush', () => {
    for (const contents of ['window', 'water', 'playerclip'] as const) {
      const world = [
        box(v3(0, 0, -16), v3(512, 512, 0), 'concrete'),
        { ...box(v3(200, 200, 0), v3(264, 264, 128), 'concrete'), contents },
      ];
      const off = compileLevel(level(world), { cull: 'off' });
      const on = compileLevel(level(world));
      // Only the see-through brush's own buried bottom side goes; the floor top stays whole.
      expect(on.stats.faces).toBeGreaterThanOrEqual(off.stats.faces - 1);
      expect(upFaces(on.bsp).some((f) => f.area === 512 * 512)).toBe(true);
    }
  });

  it('keeps duplicates and brush-entity faces', () => {
    const a = box(v3(0, 0, 0), v3(64, 64, 64), 'concrete');
    const world = [a, { ...a }, box(v3(64, 0, 0), v3(128, 64, 64), 'concrete')];
    const off = compileLevel(level(world), { cull: 'off' });
    const on = compileLevel(level(world));
    // The duplicates z-fight but both stay; the east/west faces touching the third box go.
    expect(on.stats.faces).toBe(off.stats.faces - 3);
    const withEntity = level([box(v3(0, 0, -16), v3(512, 512, 0), 'concrete')], {
      entities: [
        { classname: 'info_player_start', origin: v3(10, 10, 10) },
        {
          classname: 'func_brush',
          brushes: [box(v3(200, 200, 0), v3(264, 264, 128), 'concrete')],
        },
      ],
    });
    expect(compileLevel(withEntity).stats.faces).toBe(
      compileLevel(withEntity, { cull: 'off' }).stats.faces,
    );
  });

  it('is deterministic and leaves collision byte-identical', () => {
    const a = compileLevel(level(pillarWorld())).manifest.bsp;
    const b = compileLevel(level(pillarWorld())).manifest.bsp;
    expect(a).toBe(b);
    const src = h1WhiteoutSource();
    const off = compileLevel(src, { materials: HARMONIC_MATERIAL_LOOKUP, cull: 'off' }).bsp;
    const on = compileLevel(src, { materials: HARMONIC_MATERIAL_LOOKUP }).bsp;
    const same = (x: ArrayBufferView, y: ArrayBufferView): boolean =>
      Buffer.compare(
        Buffer.from(x.buffer, x.byteOffset, x.byteLength),
        Buffer.from(y.buffer, y.byteOffset, y.byteLength),
      ) === 0;
    expect(same(off.nodes.planeNum, on.nodes.planeNum)).toBe(true);
    expect(same(off.nodes.children, on.nodes.children)).toBe(true);
    expect(same(off.planes.normal, on.planes.normal)).toBe(true);
    expect(same(off.planes.dist, on.planes.dist)).toBe(true);
    expect(same(off.leafs.contents, on.leafs.contents)).toBe(true);
    expect(same(off.leafs.firstLeafBrush, on.leafs.firstLeafBrush)).toBe(true);
    expect(same(off.leafBrushes, on.leafBrushes)).toBe(true);
    expect(same(off.brushes.firstSide, on.brushes.firstSide)).toBe(true);
    expect(same(off.brushSides.planeNum, on.brushSides.planeNum)).toBe(true);
    expect(same(off.brushSides.texInfo, on.brushSides.texInfo)).toBe(true);
    const ca = new MapCollision(off);
    const cb = new MapCollision(on);
    const tr = (c: MapCollision, x: number, y: number): number =>
      c.traceLine({ x, y, z: 400 }, { x, y, z: -50 }, MASK_SOLID, null, emptyTrace()).fraction;
    for (let x = 0; x < 9000; x += 337) {
      for (let y = -1700; y < 1700; y += 211) expect(tr(cb, x, y)).toBe(tr(ca, x, y));
    }
  });

  it('drops at least 20% of the whiteout faces', () => {
    const c = compileLevel(h1WhiteoutSource(), { materials: HARMONIC_MATERIAL_LOOKUP });
    expect(c.stats.faces).toBeLessThanOrEqual(c.stats.facesBefore * 0.8);
  });

  it('bakes only the surviving faces', () => {
    const w = level(pillarWorld(), { ambientLight: { color: [200, 200, 200], intensity: 1 } });
    const off = compileLevel(w, { bake: 'fast', cull: 'off' });
    const on = compileLevel(w, { bake: 'fast' });
    expect(on.bsp.faces.length).toBe(on.stats.faces);
    expect(on.bsp.lighting.length).toBeLessThan(off.bsp.lighting.length);
  });
});

describe('PVS-lite', () => {
  const rooms = (portal: boolean): LevelSource =>
    level(
      [
        ...room({ min: v3(0, 0, 0), max: v3(400, 400, 200), material: 'concrete' }),
        ...room({ min: v3(1000, 0, 0), max: v3(1400, 400, 200), material: 'concrete' }),
      ],
      {
        vis: {
          zones: [
            { name: 'a', min: v3(-16, -16, -16), max: v3(416, 416, 216) },
            { name: 'b', min: v3(984, -16, -16), max: v3(1416, 416, 216) },
          ],
          portals: portal
            ? [{ a: 'a', b: 'b', min: v3(400, 100, 0), max: v3(1000, 300, 100) }]
            : [],
        },
      },
    );
  const clusterAt = (bsp: BspFile, x: number, y = 200, z = 100): number =>
    bsp.leafs.cluster[findLeaf(bsp, { x, y, z })];
  const sees = (bsp: BspFile, from: number, to: number): boolean =>
    visTest(decompressVis(bsp.visibility!, from), to);

  it('a cluster cannot see the far room without a portal path', () => {
    const { bsp } = compileLevel(rooms(false));
    expect(bsp.visibility).not.toBeNull();
    const a = clusterAt(bsp, 200);
    const b = clusterAt(bsp, 1200);
    expect(a).not.toBe(b);
    expect(sees(bsp, a, a)).toBe(true);
    expect(sees(bsp, a, b)).toBe(false);
    expect(sees(bsp, b, a)).toBe(false);
  });

  it('can see it through a portal', () => {
    const { bsp } = compileLevel(rooms(true));
    const a = clusterAt(bsp, 200);
    const b = clusterAt(bsp, 1200);
    expect(sees(bsp, a, b)).toBe(true);
    expect(sees(bsp, b, a)).toBe(true);
  });

  it('limits sight to the declared hop count', () => {
    const slabs = [0, 1, 2, 3].map((i) =>
      box(v3(i * 100, 0, 0), v3(i * 100 + 100, 100, 100), 'concrete'),
    );
    const z = (n: string, x: number) => ({ name: n, min: v3(x, 0, 0), max: v3(x + 100, 100, 100) });
    const portal = (a: string, b: string, x: number) => ({
      a,
      b,
      min: v3(x, 0, 0),
      max: v3(x, 100, 100),
    });
    const src = (hops: number): LevelSource =>
      level(slabs, {
        vis: {
          zones: [z('a', 0), z('b', 100), z('c', 200), z('d', 300)],
          portals: [portal('a', 'b', 100), portal('b', 'c', 200), portal('c', 'd', 300)],
          hops,
        },
      });
    const check = (hops: number): boolean[] => {
      const { bsp } = compileLevel(src(hops));
      const c = (x: number) => clusterAt(bsp, x, 50, 50);
      return [sees(bsp, c(50), c(150)), sees(bsp, c(50), c(250)), sees(bsp, c(50), c(350))];
    };
    expect(check(1)).toEqual([true, false, false]);
    expect(check(2)).toEqual([true, true, false]);
  });

  it('rejects a portal that touches neither zone; `all` and no vis keep visibility null', () => {
    const bad = rooms(true);
    const p = (bad.vis as { portals: { min: { x: number }; max: { x: number } }[] }).portals[0];
    p.min.x = 600;
    p.max.x = 700;
    expect(() => compileLevel(bad)).toThrow(/does not touch/);
    expect(compileLevel(rooms(true)).stats.clusters).toBeGreaterThan(1);
    expect(compileLevel({ ...rooms(true), vis: 'all' }).bsp.visibility).toBeNull();
    const plain = compileLevel(level(pillarWorld()));
    expect(plain.bsp.visibility).toBeNull();
    expect(plain.bsp.leafs.cluster.every((c) => c === 0)).toBe(true);
  });

  it('whiteout: the wreck cannot see the hut; the lane sees the hut', () => {
    const { bsp, stats } = compileLevel(h1WhiteoutSource(), {
      materials: HARMONIC_MATERIAL_LOOKUP,
    });
    expect(stats.clusters).toBeGreaterThan(3);
    const wreck = clusterAt(bsp, 300, 0, 70);
    const hut = clusterAt(bsp, 3350, 0, 70);
    const lane0 = clusterAt(bsp, 800, 0, 50);
    const lane1 = clusterAt(bsp, 2000, 0, 50);
    expect(wreck).toBeGreaterThanOrEqual(0);
    expect(sees(bsp, wreck, lane0)).toBe(true);
    expect(sees(bsp, wreck, hut)).toBe(false);
    expect(sees(bsp, lane1, hut)).toBe(true);
  });
});
