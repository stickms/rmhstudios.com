import { describe, expect, it } from 'vitest';
import { HARMONIC_MATERIAL_LOOKUP } from '../../assets';
import { bspDigest, compileLevel, room, v3, type LevelSource } from '..';
import { h1WhiteoutSource } from '../../levels/h1_whiteout';
import { lightEnvironment, pointLight, readFaceLuxels } from '.';
import { BUMP_BASIS, bumpBasisWorld, bumpTangentFrame } from '../../../tf2-game/render/bump';
import { buildLightmapAtlas, SURF_BUMPLIGHT } from '../../../tf2-game/render/lightmap';
import { rgbExp32ToLinear } from '../../../tf2-game/formats/bsp';

const STEEL = 'harmonic/steel_plate'; // has a normal map
const FLAT = 'harmonic/glass'; // has none

const compile = (src: LevelSource, bump = true, bake: 'off' | 'fast' = 'fast') =>
  compileLevel(src, { materials: HARMONIC_MATERIAL_LOOKUP, bake, bakeSettings: { bump } });

function lamp(material: string): LevelSource {
  return {
    id: 'bump_test',
    title: 'Bump test',
    world: room({
      min: v3(0, 0, 0),
      max: v3(512, 512, 192),
      material,
      floorMaterial: material,
      ceilingMaterial: material,
    }),
    entities: [
      { classname: 'info_player_start', origin: v3(100, 100, 2) },
      pointLight({
        origin: v3(128, 256, 96),
        intensity: 1.4,
        radius: 800,
        falloff: 160,
        bounce: 0,
      }),
    ],
  };
}

/** The room floor: the biggest upward face at z = 0. */
function floorFace(level: ReturnType<typeof compile>): number {
  const { bsp } = level;
  let best = -1;
  bsp.faces.forEach((f, i) => {
    if (
      bsp.planes.normal[f.planeNum * 3 + 2] === 1 &&
      Math.abs(bsp.planes.dist[f.planeNum]) < 0.01 &&
      (best < 0 || f.area > bsp.faces[best].area)
    )
      best = i;
  });
  return best;
}

function blockSum(
  level: ReturnType<typeof compile>,
  face: number,
  block: number,
  x: number,
  y: number,
) {
  const { bsp } = level;
  const f = bsp.faces[face];
  const lv = bsp.texInfo[f.texInfo].lightmapVecs;
  const w = f.lightmapTextureSizeInLuxels[0] + 1;
  const h = f.lightmapTextureSizeInLuxels[1] + 1;
  const i = Math.max(
    0,
    Math.min(w - 1, Math.round(lv[0] * x + lv[1] * y - f.lightmapTextureMinsInLuxels[0])),
  );
  const j = Math.max(
    0,
    Math.min(h - 1, Math.round(lv[4] * x + lv[5] * y - f.lightmapTextureMinsInLuxels[1])),
  );
  const o = f.lightOfs + (block * w * h + j * w + i) * 4;
  const c = rgbExp32ToLinear(bsp.lighting, o, { x: 0, y: 0, z: 0 });
  return c.x + c.y + c.z;
}

describe('bumped lightmaps (H7.2)', () => {
  it('flags and lays out four blocks per face only for materials with a normal map', () => {
    const flat = compile(lamp(STEEL), false);
    const bumped = compile(lamp(STEEL), true);
    const glass = compile(lamp(FLAT), true);
    expect(flat.bsp.texInfo.every((t) => !(t.flags & SURF_BUMPLIGHT))).toBe(true);
    expect(glass.bsp.texInfo.every((t) => !(t.flags & SURF_BUMPLIGHT))).toBe(true);
    expect(bumped.bsp.lighting.length).toBe(flat.bsp.lighting.length * 4);
    for (const f of bumped.bsp.faces) {
      if (f.lightOfs < 0) continue;
      expect(bumped.bsp.texInfo[f.texInfo].flags & SURF_BUMPLIGHT).toBeTruthy();
    }
  });

  it("'off' sets no flag and bakes nothing", () => {
    const off = compile(lamp(STEEL), true, 'off');
    expect(off.bsp.texInfo.every((t) => !(t.flags & SURF_BUMPLIGHT))).toBe(true);
    expect(off.bsp.lighting.length).toBe(0);
  });

  it('keeps the flat lightmap identical to the flat bake', () => {
    const flat = compile(lamp(STEEL), false);
    const bumped = compile(lamp(STEEL), true);
    expect(bumped.bsp.faces.length).toBe(flat.bsp.faces.length);
    let compared = 0;
    for (let i = 0; i < flat.bsp.faces.length; i++) {
      const a = readFaceLuxels(flat.bsp, i);
      const b = readFaceLuxels(bumped.bsp, i);
      expect(!!a).toBe(!!b);
      if (!a || !b) continue;
      expect(Array.from(b.rgb)).toEqual(Array.from(a.rgb));
      compared++;
    }
    expect(compared).toBeGreaterThan(0);
  });

  it('basis lightmaps differ by light direction', () => {
    const level = compile(lamp(STEEL), true);
    const { bsp } = level;
    const fi = floorFace(level);
    const f = bsp.faces[fi];
    const ti = bsp.texInfo[f.texInfo];
    const tv = ti.textureVecs;
    const frame = bumpTangentFrame(
      [tv[0], tv[1], tv[2]],
      [tv[4], tv[5], tv[6]],
      [
        bsp.planes.normal[f.planeNum * 3],
        bsp.planes.normal[f.planeNum * 3 + 1],
        bsp.planes.normal[f.planeNum * 3 + 2],
      ],
    );
    // Sample points on both sides of the lamp (x = 128) at the same height above the floor.
    for (const [x, y] of [
      [330, 256],
      [330, 380],
      [60, 256],
    ]) {
      const toLight = [128 - x, 256 - y, 96];
      const len = Math.hypot(...toLight);
      const dots = [0, 1, 2].map((b) => {
        const w = bumpBasisWorld(frame, b);
        return (w[0] * toLight[0] + w[1] * toLight[1] + w[2] * toLight[2]) / len;
      });
      const lum = [1, 2, 3].map((blk) => blockSum(level, fi, blk, x, y));
      // A basis facing the light clearly more than another is brighter than it.
      let checked = 0;
      for (let a = 0; a < 3; a++)
        for (let b = 0; b < 3; b++)
          if (dots[a] - dots[b] > 0.1) {
            expect(lum[a]).toBeGreaterThan(lum[b]);
            checked++;
          }
      expect(checked).toBeGreaterThan(0);
    }
    expect(BUMP_BASIS.length).toBe(3);
  });

  it('a flat normal reproduces the flat level under a light along the normal', () => {
    // Under the lamp (x=128,y=256 at height 96) the light is straight down the floor normal.
    const level = compile(lamp(STEEL), true);
    const fi = floorFace(level);
    const flat = blockSum(level, fi, 0, 128, 256);
    const avg = [1, 2, 3].reduce((s, b) => s + blockSum(level, fi, b, 128, 256), 0) / 3;
    expect(avg).toBeGreaterThan(flat * 0.8);
    expect(avg).toBeLessThan(flat * 1.25);
  });

  it('is deterministic, with sky light too', () => {
    const src = lamp(STEEL);
    src.entities.push(
      lightEnvironment({ intensity: 1, elevation: 60, yaw: 30, skyIntensity: 0.3 }),
    );
    const a = compile(src);
    const b = compile(src);
    expect(bspDigest(a.bsp)).toBe(bspDigest(b.bsp));
    expect(Buffer.from(a.bsp.lighting).equals(Buffer.from(b.bsp.lighting))).toBe(true);
  });

  it('the renderer atlas carries the basis pages, flat elsewhere', () => {
    const level = compile(lamp(STEEL), true);
    const atlas = buildLightmapAtlas(level.bsp, { hdr: false, bump: true });
    expect(atlas.bump).toBeDefined();
    const fi = floorFace(level);
    const x = atlas.faceXY[fi * 2];
    const y = atlas.faceXY[fi * 2 + 1];
    expect(x).toBeGreaterThanOrEqual(0);
    const d = (y * atlas.width + x) * 4;
    // At least one of the pages differs from the flat texel somewhere on the face.
    let differs = false;
    const f = level.bsp.faces[fi];
    const w = f.lightmapTextureSizeInLuxels[0] + 1;
    const h = f.lightmapTextureSizeInLuxels[1] + 1;
    for (let t = 0; t < h && !differs; t++)
      for (let s = 0; s < w && !differs; s++) {
        const o = ((y + t) * atlas.width + x + s) * 4;
        for (const p of atlas.bump!) if (p[o] !== atlas.data[o]) differs = true;
      }
    expect(differs).toBe(true);
    expect(d).toBeGreaterThanOrEqual(0);
    // Without the option no pages are built (HL2/Portal path).
    expect(buildLightmapAtlas(level.bsp, { hdr: false }).bump).toBeUndefined();
  });

  it('bump bake costs at most 2x the flat bake on h1_whiteout (fast)', () => {
    const best = (bump: boolean): number => {
      let m = Infinity;
      for (let k = 0; k < 2; k++) m = Math.min(m, compile(h1WhiteoutSource(), bump).stats.bake!.ms);
      return m;
    };
    const flat = best(false);
    const bumped = best(true);
    expect(bumped).toBeLessThan(flat * 2 + 150);
  });
});
