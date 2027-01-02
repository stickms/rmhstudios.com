import { CROPS } from '../content';
import { LEVEL_HEIGHT, TICK_MS, WATER_LEVEL, type Building, type Crop, type World } from './types';

export const tileIndex = (w: World, x: number, z: number) => z * w.size + x;
export const inBounds = (w: World, x: number, z: number) =>
  Number.isInteger(x) && Number.isInteger(z) && x >= 0 && z >= 0 && x < w.size && z < w.size;

export const buildingAt = (w: World, x: number, z: number): Building | undefined =>
  w.buildings.find((b) => b.x === x && b.z === z);

export const cropStage = (w: World, c: Pick<Crop, 'kind' | 'plantedTick'>): number => {
  const def = CROPS[c.kind];
  return Math.min(def.stages, Math.floor(((w.tick - c.plantedTick) * TICK_MS) / def.stageMs));
};

export const cropRipe = (w: World, c: Crop): boolean => cropStage(w, c) >= CROPS[c.kind].stages;

/** Chebyshev (king-move) tile distance. */
export const tileDistance = (ax: number, az: number, bx: number, bz: number): number =>
  Math.max(Math.abs(Math.round(ax) - Math.round(bx)), Math.abs(Math.round(az) - Math.round(bz)));

/** Buildings you cannot walk through. */
export const SOLID_BUILDINGS: ReadonlySet<string> = new Set(['cottage', 'stall', 'kitchen', 'harvester']);

/** World-space height of a tile's top surface (water sits at one fixed level). */
export function tileTop(w: World, x: number, z: number): number {
  const tx = Math.round(x);
  const tz = Math.round(z);
  if (!(tx >= 0 && tz >= 0 && tx < w.size && tz < w.size)) return 0;
  const i = tz * w.size + tx;
  return (w.terrain[i] === 'water' ? WATER_LEVEL : w.height[i]) * LEVEL_HEIGHT;
}
