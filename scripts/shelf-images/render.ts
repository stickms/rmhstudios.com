/**
 * Renders one recipe: loads the cached source, runs the step chain once per output width (with the recipe's pixel sizes
 * scaled to that width) and encodes the formats. The pixel work is in `effects.ts`; this file is the part that touches
 * sharp, the file system and the clock-free seeds.
 */

import { mkdirSync, readFileSync, writeFileSync, existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import sharp from 'sharp';
import * as fx from './effects';
import { outputFile, type Format, type PrepareInput, type Recipe, type Step } from './recipe';

export const ROOT = process.cwd();

/** Default quality per format: tuned for toned photographs, grain included. A recipe can override per output. */
export const QUALITY = { avif: 50, webp: 80, jpg: 82 } as const;

export async function loadSource(file: string): Promise<fx.Img> {
  const { data, info } = await sharp(file, { failOn: 'none', limitInputPixels: 400_000_000 })
    .rotate()
    .ensureAlpha()
    .raw()
    .toBuffer({ resolveWithObject: true });
  return fx.fromRaw(data, info.width, info.height, 4);
}

async function resized(img: fx.Img, width: number | undefined, height: number | undefined): Promise<fx.Img> {
  const { data, info } = await sharp(Buffer.from(fx.toRaw(img)), { raw: { width: img.w, height: img.h, channels: 4 } })
    .resize({ width, height, fit: width && height ? 'cover' : 'inside', kernel: 'lanczos3', withoutEnlargement: false })
    .raw()
    .toBuffer({ resolveWithObject: true });
  return fx.fromRaw(data, info.width, info.height, 4);
}

async function pathMask(w: number, h: number, d: string, viewBox: string): Promise<Float32Array> {
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="${viewBox}" preserveAspectRatio="none">` +
    `<rect x="-10000" y="-10000" width="30000" height="30000" fill="#000"/><path d="${d}" fill="#fff"/></svg>`;
  const { data } = await sharp(Buffer.from(svg)).resize(w, h).greyscale().raw().toBuffer({ resolveWithObject: true });
  return Float32Array.from(data, (v) => v / 255);
}

async function texturePlane(file: string, w: number, h: number): Promise<Float32Array> {
  const { data } = await sharp(join(ROOT, file), { failOn: 'none' })
    .greyscale()
    .resize(w, h, { fit: 'cover' })
    .raw()
    .toBuffer({ resolveWithObject: true });
  let sum = 0;
  for (const v of data) sum += v;
  const mean = sum / data.length || 1;
  return Float32Array.from(data, (v) => v / mean);
}

/** The prepare stage for a screen: the defaults, tuned by the recipe, or none when it says `false`. */
const prepareOf = (p: false | PrepareInput | undefined): fx.Prepare | null => (p === false ? null : { ...fx.PREPARE_DEFAULTS, ...(p ?? {}) });

/** Apply one step. `scale` is output width over the recipe's reference width. */
async function applyStep(img: fx.Img, step: Step, scale: number, seed: number): Promise<fx.Img> {
  const px = (n: number) => n * scale;
  switch (step.op) {
    case 'crop':
      return fx.cropImg(img, fx.cropRect(img.w, img.h, step));
    case 'resize':
      return resized(
        img,
        step.width ? Math.max(1, Math.round(px(step.width))) : undefined,
        step.height ? Math.max(1, Math.round(px(step.height))) : undefined,
      );
    case 'levels':
      return fx.levels(img, step.black, step.white, step.gamma);
    case 'contrast':
      return fx.contrast(img, step.amount);
    case 'grayscale':
      return fx.grayscale(img);
    case 'duotone':
      return fx.gradientMap(img, [fx.hexToRgb(step.shadow), fx.hexToRgb(step.highlight)]);
    case 'tritone':
      return fx.gradientMap(img, [fx.hexToRgb(step.shadow), fx.hexToRgb(step.mid), fx.hexToRgb(step.highlight)]);
    case 'tone':
      return fx.gradientMap(img, fx.TONES[step.preset].map(fx.hexToRgb), step.strength);
    case 'cyanotype': {
      const stops = fx.TONES.cyanotype.map(fx.hexToRgb);
      if (step.paper) stops[2] = fx.hexToRgb(step.paper);
      return fx.gradientMap(img, stops);
    }
    case 'posterize':
      return fx.posterize(img, step.levels);
    case 'threshold':
      return fx.threshold(img, step.level, fx.hexToRgb(step.ink), fx.hexToRgb(step.paper));
    case 'engraving': {
      const spacing = step.spacing !== undefined ? px(step.spacing) : img.w / step.lines;
      return fx.engraving(
        img,
        {
          spacing,
          angle: step.angle,
          gamma: step.gamma,
          minWidth: step.minWidth,
          maxWidth: step.maxWidth,
          wave: step.wave,
          crossFrom: step.crossFrom,
          crossAngle: step.crossAngle,
          ss: step.ss,
          prepare: prepareOf(step.prepare),
        },
        fx.hexToRgb(step.ink),
        fx.hexToRgb(step.paper),
      );
    }
    case 'halftone':
      return fx.halftone(img, {
        cell: step.cell !== undefined ? px(step.cell) : img.w / step.cells,
        angle: step.angle,
        mode: step.mode,
        angles: step.angles,
        ink: fx.hexToRgb(step.ink),
        paper: fx.hexToRgb(step.paper),
        gain: step.gain,
        ss: step.ss,
        prepare: prepareOf(step.prepare),
      });
    case 'dither':
      return fx.dither(img, step.palette.map(fx.hexToRgb), step.algorithm, Math.max(1, Math.round(px(step.block))));
    case 'riso':
      return fx.riso(
        img,
        fx.hexToRgb(step.paper),
        step.opacity,
        step.inks.map((ink) => ({ ...ink, cell: px(ink.cell), offset: [px(ink.offset[0]), px(ink.offset[1])] as [number, number] })),
        step.seed ?? seed,
      );
    case 'grain':
      return fx.grain(img, step.amount, px(step.size), step.seed ?? seed);
    case 'vignette':
      return fx.vignette(img, step.strength, step.radius, step.softness, fx.hexToRgb(step.color));
    case 'blur':
      return fx.blur(img, px(step.sigma));
    case 'sharpen':
      return fx.sharpen(img, step.amount, px(step.sigma));
    case 'mask': {
      const plane =
        step.shape === 'path'
          ? await pathMask(img.w, img.h, step.d as string, step.viewBox)
          : fx.shapeMask(img.w, img.h, step.shape, step.radius);
      return fx.applyAlpha(img, plane, px(step.feather));
    }
    case 'cutout':
      return fx.cutout(img, {
        tolerance: step.tolerance,
        drift: step.drift,
        cleanup: px(step.cleanup),
        keepLargest: step.keepLargest,
        holes: step.holes,
        choke: px(step.choke),
        feather: px(step.feather),
        shadow: step.shadow
          ? { dx: px(step.shadow.dx), dy: px(step.shadow.dy), blur: px(step.shadow.blur), opacity: step.shadow.opacity, color: fx.hexToRgb(step.shadow.color) }
          : { dx: 0, dy: 0, blur: 1, opacity: 0, color: [0, 0, 0] },
        keyline: px(step.keyline),
        keylineColor: fx.hexToRgb(step.keylineColor),
      });
    case 'lightLeak':
      return fx.lightLeak(img, { ...step, stops: step.stops.map(fx.hexToRgb) });
    case 'paper': {
      const plane = step.texture ? await texturePlane(step.texture, img.w, img.h) : fx.fibrePlane(img.w, img.h, step.seed ?? seed);
      return fx.multiplyTexture(img, plane, step.amount);
    }
  }
}

/** Run the whole chain for one output width. */
export async function runChain(source: fx.Img, recipe: Recipe, width: number): Promise<fx.Img> {
  const scale = width / recipe.width;
  let img = source;
  for (let i = 0; i < recipe.steps.length; i += 1) {
    const step = recipe.steps[i] as Step;
    // The last resize lands on exactly the output width, whatever the reference width rounds to.
    if (step.op === 'resize' && step.width && recipe.steps.slice(i + 1).every((s) => s.op !== 'resize')) {
      img = await resized(img, width, step.height ? Math.round(step.height * scale) : undefined);
      continue;
    }
    img = await applyStep(img, step, scale, recipe.seed * 1000 + i);
  }
  return img;
}

export type Written = { file: string; width: number; height: number; bytes: number };

export async function encode(img: fx.Img, format: Format, quality?: Partial<Record<'avif' | 'webp' | 'jpg', number>>): Promise<Buffer> {
  const base = sharp(Buffer.from(fx.toRaw(img)), { raw: { width: img.w, height: img.h, channels: 4 } });
  const opaque = !fx.hasAlpha(img);
  const flat = opaque || format === 'jpg' ? base.removeAlpha() : base;
  switch (format) {
    case 'avif':
      return flat.avif({ quality: quality?.avif ?? QUALITY.avif, effort: 4 }).toBuffer();
    case 'webp':
      return flat.webp({ quality: quality?.webp ?? QUALITY.webp, effort: 5, smartSubsample: true }).toBuffer();
    case 'jpg':
      return flat.jpeg({ quality: quality?.jpg ?? QUALITY.jpg, mozjpeg: true }).toBuffer();
    case 'png':
      return flat.png({ compressionLevel: 9, effort: 8 }).toBuffer();
  }
}

/** Render every output of a recipe from the cached source file. Returns what was written. */
export async function renderRecipe(recipe: Recipe, sourceFile: string): Promise<{ written: Written[]; alpha: boolean }> {
  const source = await loadSource(sourceFile);
  const written: Written[] = [];
  let alpha = false;
  for (const out of recipe.outputs) {
    for (const width of out.widths) {
      const img = await runChain(source, recipe, width);
      const withAlpha = fx.hasAlpha(img);
      alpha ||= withAlpha;
      const formats = out.formats ?? (withAlpha ? (['avif', 'webp', 'png'] as Format[]) : (['avif', 'webp', 'jpg'] as Format[]));
      for (const format of formats) {
        const rel = outputFile(out, width, format);
        const abs = join(ROOT, rel);
        const bytes = await encode(img, format, out.quality);
        mkdirSync(dirname(abs), { recursive: true });
        // Leave identical files alone: their mtime feeds `pnpm images:variants`.
        if (!existsSync(abs) || !readFileSync(abs).equals(bytes)) writeFileSync(abs, bytes);
        written.push({ file: rel, width: img.w, height: img.h, bytes: bytes.length });
      }
    }
  }
  return { written, alpha };
}
