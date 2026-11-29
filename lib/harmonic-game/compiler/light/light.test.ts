import { describe, expect, it } from 'vitest';
import { HARMONIC_MATERIAL_LOOKUP } from '../../assets';
import { bspDigest, compileLevel, box, room, v3, type LevelSource } from '..';
import { devBoxSource } from '../../levels/dev_box';
import { h1WhiteoutSource } from '../../levels/h1_whiteout';
import { lightEnvironment, pointLight, readFaceLuxels } from '.';
import { sampleAmbientCube, newAmbientCube } from '../../../tf2-game/render/lighting';

const CONCRETE = 'harmonic/concrete';
const compile = (src: LevelSource, bake: 'off' | 'fast' | 'full' = 'fast') =>
  compileLevel(src, { materials: HARMONIC_MATERIAL_LOOKUP, bake });

/** Mean luxel value of the face whose plane faces `n` and sits at `d`, near world point `at`. */
function faceNear(
  level: ReturnType<typeof compile>,
  n: [number, number, number],
  d: number,
): number[] {
  const { bsp } = level;
  const out: number[] = [];
  bsp.faces.forEach((f, i) => {
    const nx = bsp.planes.normal[f.planeNum * 3];
    const ny = bsp.planes.normal[f.planeNum * 3 + 1];
    const nz = bsp.planes.normal[f.planeNum * 3 + 2];
    if (
      nx === n[0] &&
      ny === n[1] &&
      nz === n[2] &&
      Math.abs(bsp.planes.dist[f.planeNum] - d) < 0.01
    )
      out.push(i);
  });
  return out;
}

/** Luxel brightness at world (x, y) of an upward face. */
function floorAt(level: ReturnType<typeof compile>, face: number, x: number, y: number): number {
  const { bsp } = level;
  const f = bsp.faces[face];
  const ti = bsp.texInfo[f.texInfo];
  const lv = ti.lightmapVecs;
  const lu = lv[0] * x + lv[1] * y - f.lightmapTextureMinsInLuxels[0];
  const lt = lv[4] * x + lv[5] * y - f.lightmapTextureMinsInLuxels[1];
  const lum = readFaceLuxels(bsp, face)!;
  const i = Math.max(0, Math.min(lum.w - 1, Math.round(lu)));
  const j = Math.max(0, Math.min(lum.h - 1, Math.round(lt)));
  const o = (j * lum.w + i) * 3;
  return lum.rgb[o] + lum.rgb[o + 1] + lum.rgb[o + 2];
}

function boxRoom(extra: LevelSource['entities'], world = [] as LevelSource['world']): LevelSource {
  return {
    id: 'light_test',
    title: 'Light test',
    world: [
      ...room({
        min: v3(0, 0, 0),
        max: v3(512, 512, 192),
        material: CONCRETE,
        floorMaterial: CONCRETE,
        ceilingMaterial: CONCRETE,
      }),
      ...world,
    ],
    entities: [{ classname: 'info_player_start', origin: v3(100, 100, 2) }, ...extra],
  };
}

describe('lightmap bake', () => {
  it('lights near the light and shadows the corner behind a pillar', () => {
    const lamp = pointLight({
      origin: v3(128, 256, 150),
      intensity: 1.2,
      radius: 700,
      falloff: 120,
      bounce: 0,
    });
    const src = boxRoom([lamp], [box(v3(176, 232, 0), v3(208, 280, 192), CONCRETE)]);
    const level = compile(src);
    const floors = faceNear(level, [0, 0, 1], 0).concat(faceNear(level, [0, 0, 1], 16));
    expect(floors.length).toBeGreaterThan(0);
    // The room's floor is the biggest upward face at the lowest level.
    const floor = floors.sort((a, b) => level.bsp.faces[b].area - level.bsp.faces[a].area)[0];
    const near = floorAt(level, floor, 128, 256);
    const shadowed = floorAt(level, floor, 300, 256); // behind the pillar, same distance band
    const lit = floorAt(level, floor, 128, 380);
    expect(near).toBeGreaterThan(0.5);
    expect(near).toBeGreaterThan(lit);
    expect(shadowed).toBeLessThan(lit * 0.7);
  });

  it('light_environment lights an open floor and not a covered one', () => {
    const src: LevelSource = {
      id: 'sun_test',
      title: 'Sun',
      world: [
        box(v3(0, 0, -16), v3(1024, 512, 0), CONCRETE),
        // A roof over the east half only.
        box(v3(512, 0, 96), v3(1024, 512, 112), CONCRETE),
      ],
      entities: [
        { classname: 'info_player_start', origin: v3(100, 100, 2) },
        lightEnvironment({ intensity: 1, elevation: 80, yaw: 0, skyIntensity: 0.2, skyAbove: 400 }),
      ],
    };
    const level = compile(src);
    const floor = faceNear(level, [0, 0, 1], 0)[0];
    const open = floorAt(level, floor, 200, 256);
    const covered = floorAt(level, floor, 760, 256);
    expect(open).toBeGreaterThan(0.5);
    expect(covered).toBeLessThan(open * 0.5);
  });

  it('is deterministic', () => {
    const a = compile(devBoxSource());
    const b = compile(devBoxSource());
    expect(bspDigest(a.bsp)).toBe(bspDigest(b.bsp));
    expect(a.bsp.lighting.length).toBeGreaterThan(0);
    expect(Buffer.from(a.bsp.lighting).equals(Buffer.from(b.bsp.lighting))).toBe(true);
  });

  it("'off' reproduces the unlit output exactly", () => {
    const lit = devBoxSource();
    const stripped: LevelSource = {
      ...lit,
      entities: lit.entities.filter((e) => !e.classname.startsWith('light')),
    };
    const off = compile(lit, 'off');
    const base = compileLevel(stripped, { materials: HARMONIC_MATERIAL_LOOKUP });
    expect(bspDigest(off.bsp)).toBe(bspDigest(base.bsp));
    expect(off.bsp.entityText).toBe(base.bsp.entityText);
    expect(off.bsp.lighting.length).toBe(0);
    expect(off.bsp.faces.every((f) => f.lightOfs === -1)).toBe(true);
    expect(off.bsp.leafAmbientLdr).toBeNull();
    expect(
      Buffer.from(off.bsp.leafs.ambientLighting!).equals(
        Buffer.from(base.bsp.leafs.ambientLighting!),
      ),
    ).toBe(true);
  });

  it('a level without lights is never baked', () => {
    const level = compile(boxRoom([]), 'fast');
    expect(level.bsp.lighting.length).toBe(0);
    expect(level.stats.bake).toBeUndefined();
  });

  it('leaf ambient cubes vary with the lights', () => {
    const level = compile(devBoxSource());
    const cube = newAmbientCube();
    const sum = (p: { x: number; y: number; z: number }): number => {
      expect(sampleAmbientCube(level.bsp, p, cube)).toBe(true);
      return cube.reduce((a, c) => a + c, 0);
    };
    const underLamp = sum(v3(160, 256, 150));
    const alcove = sum(v3(100, 90, 60));
    const underDeck = sum(v3(300, 450, 40));
    expect(new Set([underLamp, alcove, underDeck]).size).toBeGreaterThanOrEqual(2);
    expect(underLamp).toBeGreaterThan(underDeck);
  });

  it('bakes h1_whiteout within the browser budget (fast)', () => {
    const level = compile(h1WhiteoutSource(), 'fast');
    expect(level.stats.bake).toBeDefined();
    // Target 1.5 s on a quiet machine; the test allows for a loaded CI box.
    expect(level.stats.bake!.ms).toBeLessThan(4000);
    expect(level.bsp.lighting.length).toBeGreaterThan(0);
  });
});
