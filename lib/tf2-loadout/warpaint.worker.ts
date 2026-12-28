/**
 * Runs the war paint compositor off the main thread: fetches a kit's script and the textures it reads,
 * composites the chosen wear level for the seed, and hands back 8-bit RGBA. Textures are kept between
 * requests, so dragging the seed slider only pays for the composite.
 */

import { fetchFile } from '@/lib/core/fetch-file';
import { compileWasm } from '@/lib/core/compile-wasm';
import coreUrl from './wasm/paint_core.wasm?url';
import { kitTextureUrl, kitUrl, texturesOf, type KitScript } from './warpaint';
import { Compositor, type TextureId } from './warpaint-compose';

export interface PaintRequest {
  id: number;
  script: string;
  wear: number;
  seed: number;
  size: number;
}

export type PaintResponse =
  | {
      id: number;
      ok: true;
      w: number;
      h: number;
      rgba: Uint8ClampedArray;
    }
  | {
      id: number;
      ok: false;
    };

const MAX_CACHED = 80;
const scripts = new Map<string, Promise<KitScript | null>>();
const textures = new Map<string, Promise<TextureId | null>>();

let compositor: Promise<Compositor> | undefined;
/** The one compositor, made on the first paint; a failed load is tried again on the next. */
const getCompositor = () =>
  (compositor ??= compileWasm(coreUrl).then(
    (module) => new Compositor(module),
    (error: unknown) => {
      compositor = undefined;
      throw error;
    },
  ));
let white: TextureId | undefined;

function remember<T>(cache: Map<string, Promise<T>>, key: string, make: () => Promise<T>): Promise<T> {
  let hit = cache.get(key);
  if (!hit) {
    hit = make();
    cache.set(key, hit);
    // A failed load must not be remembered forever (the sync may publish it later).
    void hit.then((v) => v === null && cache.delete(key));
  }
  return hit;
}

/** Drop the oldest entries over the limit. Run between paints (the page sends one at a time), when none is in use. */
async function trim(): Promise<void> {
  for (const key of scripts.keys()) {
    if (scripts.size <= MAX_CACHED) break;
    scripts.delete(key);
  }
  for (const [key, loading] of textures) {
    if (textures.size <= MAX_CACHED) break;
    textures.delete(key);
    const id = await loading;
    if (id !== null) (await getCompositor()).release(id);
  }
}

const loadScript = (name: string) =>
  remember(scripts, name, async () => {
    const res = await fetchFile(kitUrl(name)).catch(() => null);
    return res?.ok ? ((await res.json()) as KitScript) : null;
  });

const loadTexture = (path: string) =>
  remember(textures, path, async () => {
    const res = await fetchFile(kitTextureUrl(path)).catch(() => null);
    if (!res?.ok) return null;
    // `none`: the group maps hold ids, which a colour conversion would change.
    const bitmap = await createImageBitmap(await res.blob(), {
      colorSpaceConversion: 'none',
    });
    const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
    const ctx = canvas.getContext('2d', {
      willReadFrequently: true,
    });
    if (!ctx) return null;
    ctx.drawImage(bitmap, 0, 0);
    bitmap.close();
    const { data, width, height } = ctx.getImageData(0, 0, canvas.width, canvas.height);
    return (await getCompositor()).add({ w: width, h: height, data });
  });

async function paint(req: PaintRequest): Promise<PaintResponse> {
  const [painter, script] = await Promise.all([getCompositor(), loadScript(req.script)]);
  const tree = script?.w[Math.min(5, Math.max(1, req.wear)) - 1];
  if (!tree)
    return {
      id: req.id,
      ok: false,
    };
  const paths = [...texturesOf(tree)];
  const loaded = await Promise.all(paths.map(loadTexture));
  // The stock models' ambient-occlusion maps are not in the game files; AO only darkens, so none is white.
  white ??= painter.add({ w: 1, h: 1, data: new Uint8ClampedArray([255, 255, 255, 255]) });
  const byPath = new Map(paths.map((p, i) => [p, loaded[i] ?? (p.endsWith('_ao') ? white : undefined)] as const));
  const out = painter.compose(tree, {
    size: req.size,
    seed: req.seed,
    wear: req.wear,
    texture: (p) => byPath.get(p),
  });
  await trim();
  return {
    id: req.id,
    ok: true,
    w: out.w,
    h: out.h,
    rgba: out.data,
  };
}

self.onmessage = (e: MessageEvent<PaintRequest>) => {
  paint(e.data).then(
    (res) => (self as unknown as Worker).postMessage(res, res.ok ? [res.rgba.buffer as ArrayBuffer] : []),
    () =>
      (self as unknown as Worker).postMessage({
        id: e.data.id,
        ok: false,
      } satisfies PaintResponse),
  );
};
