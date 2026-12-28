import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { CORES } from '../../../scripts/wasm/cores.mjs';
import { rng, texturesOf, type PaintNode } from '../warpaint';
import { Compositor, type RenderOptions, type Rgba, type TextureId } from '../warpaint-compose';

const compositor = new Compositor(new WebAssembly.Module(readFileSync(CORES.paint.wasmPath)));

/** A 4x4 texture, a colour per column. */
const columns = (at: (x: number) => [number, number, number]) => {
  const data = new Uint8ClampedArray(4 * 4 * 4);
  for (let i = 0; i < 16; i++) data.set([...at(i % 4), 255], i * 4);
  return compositor.add({ w: 4, h: 4, data });
};

const textures: Record<string, TextureId> = {
  red: columns(() => [255, 0, 0]),
  blue: columns(() => [0, 0, 255]),
  half: columns(() => [128, 128, 128]),
  // group ids 64 (left) and 96 (right), as the game stores them
  groups: columns((x) => (x < 2 ? [64, 64, 64] : [96, 96, 96])),
  edge: columns((x) => (x < 2 ? [0, 0, 0] : [255, 255, 255])),
};
const opts = (seed = 1) => ({
  size: 4,
  seed,
  wear: 1,
  texture: (p: string) => textures[p],
});
const compose = (tree: PaintNode, o: RenderOptions) => compositor.compose(tree, o);
const px = (r: Rgba, x: number, y = 0) => Array.from(r.data.slice((y * r.w + x) * 4, (y * r.w + x) * 4 + 3));

describe('compose', () => {
  it('multiplies layers', () => {
    const r = compose(['m', ['t', 'red', 0, {}], ['t', 'half', 0, {}]], opts());
    expect(px(r, 1)).toEqual([128, 0, 0]);
  });

  it('adds layers, clamped', () => {
    const r = compose(['a', ['t', 'red', 0, {}], ['t', 'half', 0, {}]], opts());
    expect(px(r, 0)).toEqual([255, 128, 128]);
  });

  it('paints the layer over the base only where the groups mask selects', () => {
    const tree: PaintNode = ['l', ['t', 'red', 0, {}], ['t', 'blue', 0, {}], ['s', 'groups', [96]]];
    const r = compose(tree, opts());
    expect(px(r, 0)).toEqual([255, 0, 0]);
    expect(px(r, 3)).toEqual([0, 0, 255]);
  });

  it('selects several groups, and tolerates a level or two of compression error', () => {
    const tree: PaintNode = ['s', 'groups', [64, 97]];
    const r = compose(tree, opts());
    expect(px(r, 0)).toEqual([255, 255, 255]);
    expect(px(r, 3)).toEqual([255, 255, 255]);
    expect(px(compose(['s', 'groups', [10]], opts()), 0)).toEqual([0, 0, 0]);
  });

  it('applies levels: black point, gamma and offset', () => {
    // grey 128, black 128 → 0; then +offset 51
    const r = compose(
      [
        't',
        'half',
        0,
        {
          b: [128, 128],
          o: [51, 51],
        },
      ],
      opts(),
    );
    expect(px(r, 0)[0]).toBe(51);
    const g = compose(
      [
        't',
        'half',
        0,
        {
          g: [2, 2],
        },
      ],
      opts(),
    );
    expect(px(g, 0)[0]).toBe(64); // (128 / 255)^2
  });

  it('draws the same pattern for the same seed and a different one for another', () => {
    const tree: PaintNode = [
      't',
      'edge',
      0,
      {
        r: [0, 360],
        u: [0, 1],
        v: [0, 1],
      },
    ];
    const a = compose(tree, opts(7));
    const b = compose(tree, opts(7));
    const c = compose(tree, opts(8));
    expect(Array.from(a.data)).toEqual(Array.from(b.data));
    expect(Array.from(a.data)).not.toEqual(Array.from(c.data));
  });

  it('draws different values per wear level', () => {
    const tree: PaintNode = [
      't',
      'edge',
      0,
      {
        r: [0, 360],
        u: [0, 1],
      },
    ];
    const one = compose(tree, {
      ...opts(7),
      wear: 1,
    });
    const two = compose(tree, {
      ...opts(7),
      wear: 2,
    });
    expect(Array.from(one.data)).not.toEqual(Array.from(two.data));
  });

  it('treats a missing texture as grey instead of failing', () => {
    expect(px(compose(['t', 'nope', 0, {}], opts()), 0)).toEqual([128, 128, 128]);
  });

  it('samples between texels and wraps, as the plain formula does', () => {
    // 8 pixels over 4 texels: each lands a quarter of the way between two, the first and last across the edge
    const r = compose(['t', 'edge', 0, {}], { ...opts(), size: 8 });
    expect(Array.from({ length: 8 }, (_, x) => px(r, x)[0])).toEqual([64, 0, 0, 64, 191, 255, 255, 191]);
  });

  it('reuses the room of a released texture', () => {
    const white = compositor.add({ w: 1, h: 1, data: new Uint8ClampedArray([255, 255, 255, 255]) });
    compositor.release(white);
    expect(columns(() => [9, 9, 9])).toBe(white);
    expect(px(compose(['t', 'red', 0, {}], opts()), 0)).toEqual([255, 0, 0]);
  });

  it('paints the layer when a lerp script has no mask', () => {
    const r = compose(['l', ['t', 'red', 0, {}], ['t', 'blue', 0, {}]], opts());
    expect(px(r, 0)).toEqual([0, 0, 255]);
  });
});

describe('texturesOf / rng', () => {
  it('lists every texture a tree reads, groups and team variants included', () => {
    const tree: PaintNode = [
      'm',
      ['t', 'a', 'a_red', {}],
      ['l', ['t', 'b', 0, {}], ['t', 'c', 0, {}], ['s', 'g', [1]]],
    ];
    expect([...texturesOf(tree)].sort()).toEqual(['a', 'a_red', 'b', 'c', 'g']);
    expect(texturesOf(null).size).toBe(0);
  });

  it('is a repeatable generator in [0, 1)', () => {
    const a = rng(5);
    const b = rng(5);
    for (let i = 0; i < 50; i++) {
      const v = a();
      expect(v).toBe(b());
      expect(v).toBeGreaterThanOrEqual(0);
      expect(v).toBeLessThan(1);
    }
  });
});

describe('paint kit paths', () => {
  it('serves only kit scripts and kit textures', async () => {
    const { isSafePaintkitPath } = await import('../paintkits.server');
    expect(isSafePaintkitPath('kits/concealedkiller_sniperrifle_nightowl.json')).toBe(true);
    expect(isSafePaintkitPath('tex/patterns/camo/geometric.webp')).toBe(true);
    expect(isSafePaintkitPath('tex/models/weapons/c_models/c_pistol/p_pistol_groups.webp')).toBe(true);
    for (const bad of [
      'kits/../secret.json',
      'tex/../x.webp',
      'kits/a/b.json',
      'tex/a.png',
      '_state.json',
      'kits/UPPER.json',
      'tex//x.webp',
    ]) {
      expect(isSafePaintkitPath(bad)).toBe(false);
    }
  });
});
