/**
 * War paint compositor: runs a kit's pattern script (see scripts/tf2-assets/paintkits.py) to make the
 * texture a painted weapon is drawn with.
 *
 * The game builds that texture from a tree of operations over its own texture files: `t` looks a
 * texture up (rotated, scaled, offset and level-adjusted by values drawn once from the seed), `m`
 * multiplies layers, `a` adds them, `l` blends the second over the first by a mask, and `s` is a mask
 * from a weapon's "groups" map (each region of the weapon has an id).
 *
 * This file walks the tree and draws the seed's values; the pixels are worked out in Rust compiled to
 * WebAssembly (paint-core/, built by `pnpm paint:wasm`), which keeps a stack of layers. DOM-free, so it runs
 * in the worker and in the tests.
 *
 * What is exact and what is not: the tree, the groups masks and the layering are the game's. The seed's
 * random draws are ours (the game's generator is not public), so the same seed gives the same paint here
 * every time but not necessarily the same one the game would; and the level adjustment (black, offset,
 * gamma) is our reading of those three numbers.
 */
import { lerp } from '@/lib/core/math';
import { rng, type PaintNode, type Range } from './warpaint';

const PAINT_ABI_VERSION = 1;

interface PaintCoreExports {
  memory: WebAssembly.Memory;
  paint_abi_version(): number;
  paint_texture_new(id: number, width: number, height: number): number;
  paint_texture_free(id: number): void;
  paint_begin(size: number): void;
  paint_push_texture(
    id: number,
    cos: number,
    sin: number,
    scale: number,
    du: number,
    dv: number,
    black: number,
    offset: number,
    gamma: number,
  ): void;
  paint_push_mask(id: number, ...words: number[]): void;
  paint_push_fill(value: number): void;
  paint_multiply(): void;
  paint_add(): void;
  paint_blend(): void;
  paint_drop_under(): void;
  paint_finish(): number;
}

/** 8-bit RGBA. */
export interface Rgba {
  w: number;
  h: number;
  data: Uint8ClampedArray;
}

/** A texture held in the compositor's memory until it is released. */
export type TextureId = number & { readonly __texture: unique symbol };

export interface RenderOptions {
  /** Output size in pixels (a square). */
  size: number;
  seed: number;
  wear: number;
  /** A texture by path; missing ones are treated as mid grey. */
  texture: (path: string) => TextureId | undefined;
}

export class Compositor {
  private readonly core: PaintCoreExports;
  private readonly free: number[] = [];
  private count = 0;
  private readonly grey: TextureId;

  constructor(module: WebAssembly.Module) {
    this.core = new WebAssembly.Instance(module, {}).exports as unknown as PaintCoreExports;
    const version = this.core.paint_abi_version();
    if (version !== PAINT_ABI_VERSION) throw new Error(`paint core ABI ${version} does not match ${PAINT_ABI_VERSION}`);
    this.grey = this.add({ w: 1, h: 1, data: new Uint8ClampedArray([128, 128, 128, 255]) });
  }

  add(image: Rgba): TextureId {
    const id = this.free.pop() ?? this.count++;
    const at = this.core.paint_texture_new(id, image.w, image.h);
    new Uint8Array(this.core.memory.buffer, at, image.data.length).set(image.data);
    return id as TextureId;
  }

  release(id: TextureId): void {
    this.core.paint_texture_free(id);
    this.free.push(id);
  }

  /**
   * Composite one wear level. The random values for each texture lookup are drawn in tree order, seven per
   * lookup whether or not the script gives a range, so adding a range to a script never reshuffles the
   * others.
   */
  compose(tree: PaintNode, opts: RenderOptions): Rgba {
    const { core } = this;
    const { size } = opts;
    const rand = rng((opts.seed * 2654435761 + opts.wear * 40503) >>> 0);
    const draw = (r: Range | undefined, fallback: number): number => {
      const t = rand();
      return r ? lerp(r[0], r[1], t) : fallback;
    };

    /** Leaves one layer on the stack. */
    const run = (node: PaintNode): void => {
      switch (node[0]) {
        case 't': {
          const p = node[3];
          const rot = (draw(p.r, 0) * Math.PI) / 180;
          const du = draw(p.u, 0);
          const dv = draw(p.v, 0);
          const scale = draw(p.s, 1);
          const black = draw(p.b, 0);
          const offset = draw(p.o, 0);
          const gamma = draw(p.g, 1);
          const id = opts.texture(node[1]) ?? this.grey;
          core.paint_push_texture(id, Math.cos(rot), Math.sin(rot), scale, du, dv, black, offset, gamma);
          return;
        }
        case 's': {
          const groups = opts.texture(node[1]);
          if (groups === undefined) return core.paint_push_fill(0);
          const wanted = new Uint32Array(8);
          for (const id of node[2]) {
            // a lossy copy of the map can be a level or two off
            for (let near = Math.max(0, id - 2); near <= Math.min(255, id + 2); near++) wanted[near >> 5]! |= 1 << (near & 31);
          }
          return core.paint_push_mask(groups, ...wanted);
        }
        case 'm':
        case 'a': {
          const kids = node.slice(1) as PaintNode[];
          if (kids.length === 0) return core.paint_push_fill(node[0] === 'm' ? 1 : 0);
          kids.forEach((kid, k) => {
            run(kid);
            if (k > 0) (node[0] === 'm' ? core.paint_multiply : core.paint_add)();
          });
          return;
        }
        case 'l': {
          const [base, over, mask] = node.slice(1) as PaintNode[];
          if (!base) return core.paint_push_fill(0);
          run(base);
          if (over) run(over);
          if (mask) {
            run(mask);
            core.paint_blend();
          } else if (over) {
            // a script missing its mask paints the layer
            core.paint_drop_under();
          }
        }
      }
    };

    core.paint_begin(size);
    run(tree);
    const at = core.paint_finish();
    return { w: size, h: size, data: new Uint8ClampedArray(core.memory.buffer, at, size * size * 4).slice() };
  }
}
