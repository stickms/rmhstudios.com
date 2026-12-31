/**
 * Made-up maps for the recordings: a JSON description that both sides turn into the same BspFile (`tests/support`
 * reads it), so that no game content is needed.
 */
import type { BspFile } from "../../../../lib/tf2-game/formats/bsp";
import { BspEntity } from "../../../../lib/tf2-game/formats/keyvalues";

/** [nx, ny, nz, dist] outward planes of a brush. */
export interface BrushSpec {
  planes: number[][];
  contents: number;
  /** Index into `materials`, or -1. */
  tex: number;
  mins: number[];
  maxs: number[];
}

export interface MapSpec {
  /** Material name and SURF_* flags. */
  materials: Array<[string, number]>;
  /** Model 0 is the world, the others are brush entities ("*1"…). */
  models: BrushSpec[][];
  entities: Array<Array<[string, string]>>;
}

export const box = (
  mins: number[],
  maxs: number[],
  tex = 0,
  contents = 1,
): BrushSpec => ({
  planes: [
    [1, 0, 0, maxs[0]],
    [-1, 0, 0, -mins[0]],
    [0, 1, 0, maxs[1]],
    [0, -1, 0, -mins[1]],
    [0, 0, 1, maxs[2]],
    [0, 0, -1, -mins[2]],
  ],
  contents,
  tex,
  mins,
  maxs,
});

/** A ramp rising along +x. */
export const ramp = (mins: number[], maxs: number[], tex = 0): BrushSpec => {
  const run = maxs[0] - mins[0];
  const rise = maxs[2] - mins[2];
  const l = Math.hypot(run, rise);
  const b = box(mins, maxs, tex);
  const n = [Math.fround(-rise / l), 0, Math.fround(run / l)];
  b.planes.push([...n, Math.fround(n[0] * mins[0] + n[2] * mins[2])]);
  return b;
};

/** A closed room with walls 64 thick; `size` is half its width. */
export const room = (size: number, height: number, tex = 0): BrushSpec[] => {
  const t = 64;
  const o = size + t;
  return [
    box([-o, -o, -t], [o, o, 0], tex),
    box([-o, -o, height], [o, o, height + t], tex),
    box([-o, -o, 0], [-size, o, height], tex),
    box([size, -o, 0], [o, o, height], tex),
    box([-size, -o, 0], [size, -size, height], tex),
    box([-size, size, 0], [size, o, height], tex),
  ];
};

/** Every model is one leaf with all its brushes. */
export function buildBsp(spec: MapSpec): BspFile {
  const normal: number[] = [];
  const dist: number[] = [];
  const type: number[] = [];
  const sides = {
    planeNum: [] as number[],
    texInfo: [] as number[],
    dispInfo: [] as number[],
    bevel: [] as number[],
  };
  const brushes = {
    firstSide: [] as number[],
    numSides: [] as number[],
    contents: [] as number[],
  };
  const leafs = {
    firstLeafBrush: [] as number[],
    numLeafBrushes: [] as number[],
  };
  const leafBrushes: number[] = [];
  const models = spec.models.map((list, m) => {
    leafs.firstLeafBrush.push(leafBrushes.length);
    leafs.numLeafBrushes.push(list.length);
    const lo = [Infinity, Infinity, Infinity];
    const hi = [-Infinity, -Infinity, -Infinity];
    for (const b of list) {
      leafBrushes.push(brushes.firstSide.length);
      brushes.firstSide.push(sides.planeNum.length);
      brushes.numSides.push(b.planes.length);
      brushes.contents.push(b.contents);
      for (const [x, y, z, d] of b.planes) {
        sides.planeNum.push(dist.length);
        sides.texInfo.push(b.tex);
        sides.dispInfo.push(0);
        sides.bevel.push(0);
        normal.push(x, y, z);
        dist.push(d);
        type.push(x === 1 ? 0 : y === 1 ? 1 : z === 1 ? 2 : 3);
      }
      for (let k = 0; k < 3; k++) {
        lo[k] = Math.min(lo[k], b.mins[k]);
        hi[k] = Math.max(hi[k], b.maxs[k]);
      }
    }
    if (!list.length) {
      lo.fill(0);
      hi.fill(0);
    }
    return {
      mins: { x: lo[0], y: lo[1], z: lo[2] },
      maxs: { x: hi[0], y: hi[1], z: hi[2] },
      origin: { x: 0, y: 0, z: 0 },
      headNode: -1 - m,
      firstFace: 0,
      numFaces: 0,
    };
  });
  return {
    planes: {
      count: dist.length,
      normal: new Float32Array(normal),
      dist: new Float32Array(dist),
      type: new Int32Array(type),
    },
    nodes: {
      count: 0,
      planeNum: new Int32Array(0),
      children: new Int32Array(0),
      mins: new Int16Array(0),
      maxs: new Int16Array(0),
      firstFace: new Uint16Array(0),
      numFaces: new Uint16Array(0),
    },
    leafs: {
      count: models.length,
      firstLeafBrush: new Uint16Array(leafs.firstLeafBrush),
      numLeafBrushes: new Uint16Array(leafs.numLeafBrushes),
    },
    leafBrushes: new Uint16Array(leafBrushes),
    brushes: {
      count: brushes.firstSide.length,
      firstSide: new Int32Array(brushes.firstSide),
      numSides: new Int32Array(brushes.numSides),
      contents: new Int32Array(brushes.contents),
    },
    brushSides: {
      count: sides.planeNum.length,
      planeNum: new Uint16Array(sides.planeNum),
      texInfo: new Int16Array(sides.texInfo),
      dispInfo: new Int16Array(sides.dispInfo),
      bevel: new Int16Array(sides.bevel),
    },
    texInfo: spec.materials.map(([, flags], i) => ({
      textureVecs: new Float32Array(8),
      lightmapVecs: new Float32Array(8),
      flags,
      texData: i,
    })),
    texData: spec.materials.map(([name]) => ({
      reflectivity: { x: 0, y: 0, z: 0 },
      nameStringTableId: 0,
      name,
      width: 0,
      height: 0,
      viewWidth: 0,
      viewHeight: 0,
    })),
    models,
    entities: spec.entities.map(
      (props) =>
        new BspEntity(props.map(([k, v]) => [k, v] as [string, string])),
    ),
    staticProps: null,
    pakfile: new Uint8Array(0),
    dispInfos: [],
  } as unknown as BspFile;
}

export const SURFACES = `
"default" { "friction" "0.8" "elasticity" "0.25" "density" "2000" "stepleft" "Default.StepLeft" "stepright" "Default.StepRight" "impacthard" "Default.ImpactHard" "impactsoft" "Default.ImpactSoft" "gamematerial" "C" }
"metal" { "density" "2700" "elasticity" "0.1" "friction" "0.6" "impacthard" "Metal.Hard" "impactsoft" "Metal.Soft" "stepleft" "Metal.StepLeft" "gamematerial" "M" }
"metal_box" { "base" "metal" "elasticity" "0.05" "impactsoft" "MetalBox.Soft" }
"rubber" { "elasticity" "1.4" "friction" "0.95" "jumpfactor" "1.2" "impacthard" "Rubber.Hard" }
"ice" { "friction" "0.1" "maxspeedfactor" "0.8" "elasticity" "0" }
"ladder" { "climbable" "1" "base" "metal" }
"wood_crate" { "density" "500" "elasticity" "0.2" "impacthard" "Wood.Hard" "impactsoft" "Wood.Soft" }
`;
