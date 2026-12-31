/** Scripts of war paints, right and broken, and the pictures they make. */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import {
  kitTextureUrl,
  kitUrl,
  texturesOf,
  type PaintNode,
  type Range,
  type TexParams,
} from '@/lib/tf2-loadout/warpaint';
import { Compositor, type TextureId } from '@/lib/tf2-loadout/warpaint-compose';
import type { Case } from '../../../../scripts/web-rs/compare';
import { dice, type Dice } from './base';

export const KEPT = 80;
const WASM = join(import.meta.dirname, '../../../../lib/tf2-loadout/wasm/paint_core.wasm');
const compositor = new Compositor(new WebAssembly.Module(readFileSync(WASM)));

const PATHS = ['patterns/a', 'patterns/B c', 'models/groups', 'p_é_ao', 'gone', 'models/x_ao'];

function lay(d: Dice): TexParams {
  const range = (low: number, high: number): Range => [d.range(low, high), d.range(low, high)];
  const out: TexParams = {};
  if (d.odds(0.5)) out.r = d.odds(0.5) ? [0, 360] : range(-90, 400);
  if (d.odds(0.5)) out.u = range(-2, 2);
  if (d.odds(0.5)) out.v = [0, 1];
  if (d.odds(0.5)) out.s = range(0.2, 6);
  if (d.odds(0.3)) out.b = d.odds(0.2) ? [255, 255] : range(0, 200);
  if (d.odds(0.3)) out.o = range(-80, 80);
  if (d.odds(0.3)) out.g = range(0.3, 3);
  return out;
}

function tree(d: Dice, deep: number): PaintNode {
  const kind = deep ? d.pick(['t', 't', 's', 'm', 'a', 'l', 'l'] as const) : d.pick(['t', 't', 's'] as const);
  const kids = (most: number) => Array.from({ length: d.odds(0.1) ? d.upTo(most + 1) : most }, () => tree(d, deep - 1));
  switch (kind) {
    case 't':
      return ['t', d.pick(PATHS), d.odds(0.2) ? 'patterns/blue' : 0, lay(d)];
    case 's':
      return ['s', d.pick(PATHS), Array.from({ length: d.upTo(8) }, () => d.upTo(260))];
    case 'l':
      return ['l', ...kids(3)];
    default:
      return [kind, ...kids(2)];
  }
}

export function* cases(count: number): Generator<Case> {
  for (let i = 0; i < count; i++) {
    const d = dice(i * 7919 + 5);
    const node = tree(d, 3);
    // The other side makes the same pictures from the same dice.
    const textures = PATHS.filter((path) => path !== 'gone').map((path) => ({
      path,
      w: 1 + d.upTo(9),
      h: 1 + d.upTo(9),
      seed: d.upTo(1e6),
    }));
    const held = new Map<string, TextureId>();
    for (const { path, w, h, seed } of textures) {
      const own = dice(seed);
      held.set(
        path,
        compositor.add({ w, h, data: Uint8ClampedArray.from({ length: w * h * 4 }, () => own.upTo(256)) }),
      );
    }
    const [size, seed, wear] = [1 + d.upTo(24), d.odds(0.7) ? d.upTo(1e9) : d.upTo(50), 1 + d.upTo(5)];
    const out = compositor.compose(node, { size, seed, wear, texture: (path) => held.get(path) });
    for (const id of held.values()) compositor.release(id);
    yield {
      ask: { tree: JSON.stringify(node), textures, size, seed, wear },
      got: {
        pixels: [...out.data],
        reads: [...texturesOf(node)],
        urls: textures.map(({ path }) => [kitUrl(path), kitTextureUrl(path)]),
      },
    };
  }
}
