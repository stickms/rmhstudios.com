/**
 * The recipe format `pnpm shelf:build` renders: a JSON array in `public/<feature>/images.recipes.json` (or under
 * `features/`), one entry per treated picture. A recipe names the fetched source (the `--as` path it was fetched
 * under), a chain of steps and the outputs. Everything is deterministic: the same recipe and the same source give the
 * same bytes, and every random step takes a seed.
 *
 * Pixel sizes in a step (a halftone cell, a grain size, a blur) are written for `width`, the reference width. An output
 * at another width runs the whole chain again with those sizes scaled, so a 640 px file has the same look as the
 * 1280 px one and no dots are resampled into moire.
 */

import { z } from 'zod';

const hex = z.string().regex(/^#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/, 'colour must be #rgb or #rrggbb');
const unit = z.number().min(0).max(1);
const byte = z.number().min(0).max(255);
const pair = z.tuple([z.number(), z.number()]);

/** The prepare stage in front of a screen: `false` leaves the picture's tone alone, an object tunes the defaults. */
const prepare = z
  .union([
    z.literal(false),
    z
      .object({
        low: z.number().min(0).max(20).optional(),
        high: z.number().min(80).max(100).optional(),
        gamma: z.number().min(0.3).max(3).optional(),
        autoGamma: unit.optional(),
        local: unit.optional(),
        localRadius: z.number().min(0.01).max(0.3).optional(),
        sharpen: z.number().min(0).max(3).optional(),
      })
      .strict(),
  ])
  .optional();

const risk = (hexColour: string) => {
  const n = parseInt(hexColour.replace('#', '').padEnd(6, '0').slice(0, 6), 16);
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  return r > 190 && g < 100 && b < 100;
};

const crop = z
  .object({
    op: z.literal('crop'),
    /** A rectangle as fractions of the source ... */
    x: unit.optional(),
    y: unit.optional(),
    w: unit.optional(),
    h: unit.optional(),
    /** ... or a focal point, an aspect ratio ("4:5" or a number, width over height) and a zoom of 1 or more. */
    focus: z.tuple([unit, unit]).optional(),
    aspect: z.union([z.string().regex(/^\d+(\.\d+)?:\d+(\.\d+)?$/), z.number().positive()]).optional(),
    zoom: z.number().min(1).max(20).default(1),
  })
  .strict()
  .refine((c) => (c.w !== undefined && c.h !== undefined) || c.aspect !== undefined || c.zoom > 1, {
    message: 'crop needs a rectangle (x, y, w, h) or an aspect and a focus',
  });

const steps = [
  crop,
  z
    .object({
      op: z.literal('resize'),
      width: z.number().int().min(16).max(8000).optional(),
      height: z.number().int().min(16).max(8000).optional(),
    })
    .strict()
    .refine((r) => r.width !== undefined || r.height !== undefined, { message: 'resize needs a width or a height' }),
  z
    .object({
      op: z.literal('levels'),
      black: byte.default(0),
      white: byte.default(255),
      gamma: z.number().min(0.1).max(5).default(1),
    })
    .strict(),
  z.object({ op: z.literal('contrast'), amount: z.number().min(-1).max(1) }).strict(),
  z.object({ op: z.literal('grayscale') }).strict(),
  z
    .object({
      op: z.literal('inkAlpha'),
      /** Luma at or below `low` is full ink (alpha 1), at or above `high` is paper (alpha 0); a smoothstep between. */
      low: byte.default(60),
      high: byte.default(200),
      /** The colour the ink prints in. */
      fill: hex.default('#000000'),
      /** Light ink on a darker ground (a silver scroll on gilt): the light end becomes solid instead. */
      invert: z.boolean().default(false),
    })
    .strict(),
  z
    .object({
      op: z.literal('seamless'),
      /** Width of the cross-faded band, as a share of the side. */
      feather: z.number().min(0.02).max(0.4).default(0.12),
    })
    .strict(),
  z.object({ op: z.literal('duotone'), shadow: hex, highlight: hex }).strict(),
  z.object({ op: z.literal('tritone'), shadow: hex, mid: hex, highlight: hex }).strict(),
  z
    .object({ op: z.literal('tone'), preset: z.enum(['sepia', 'selenium']), strength: unit.default(1) })
    .strict(),
  z.object({ op: z.literal('cyanotype'), paper: hex.optional() }).strict(),
  z.object({ op: z.literal('posterize'), levels: z.number().int().min(2).max(32) }).strict(),
  z
    .object({
      op: z.literal('threshold'),
      level: byte.default(128),
      ink: hex.default('#000000'),
      paper: hex.default('#ffffff'),
    })
    .strict(),
  z
    .object({
      op: z.literal('engraving'),
      /** Lines across the output width: the spacing is width / lines, so it holds at every size. */
      lines: z.number().min(40).max(600).default(180),
      /** Spacing in pixels at the reference width; overrides `lines`. */
      spacing: z.number().min(2).max(60).optional(),
      angle: z.number().min(-180).max(180).default(40),
      ink: hex.default('#1a1612'),
      paper: hex.default('#efe6d2'),
      gamma: z.number().min(0.2).max(4).default(0.9),
      /** Narrowest and widest line, as shares of the spacing. */
      minWidth: unit.default(0.06),
      maxWidth: unit.default(0.88),
      /** Sideways ripple of the lines, in spacings: gives the burin-cut sway. 0 is ruled straight. */
      wave: z.number().min(0).max(3).default(0.1),
      /** Darkness (0..1) past which a crossing set of lines joins the main set; 1 switches the cross-hatch off. */
      crossFrom: z.number().min(0.3).max(1).default(0.78),
      /** Direction of the crossing set, in degrees from the main one. */
      crossAngle: z.number().min(10).max(170).default(65),
      /** Supersampling per axis for the line edges. */
      ss: z.number().int().min(1).max(5).default(3),
      prepare,
    })
    .strict(),
  z
    .object({
      op: z.literal('halftone'),
      /** Dots across the output width (the dot pitch is width / cells): 120 is a coarse newsprint look at 1280. */
      cells: z.number().min(20).max(400).default(140),
      /** Pitch in pixels at the reference width; overrides `cells`. */
      cell: z.number().min(3).max(80).optional(),
      /** `mono` is one ink at `angle` (classic 45); `cmyk` screens cyan, magenta, yellow and black at `angles`. */
      mode: z.enum(['mono', 'cmyk']).default('mono'),
      angle: z.number().min(-180).max(180).default(45),
      angles: z.tuple([z.number(), z.number(), z.number(), z.number()]).default([15, 75, 0, 45]),
      ink: hex.default('#1a1612'),
      paper: hex.default('#efe6d2'),
      /** Dot gain: extra midtone area the ink spreads to (0.1 = a 50 % dot prints about 60 %). */
      gain: z.number().min(0).max(0.3).default(0.1),
      ss: z.number().int().min(1).max(5).default(3),
      prepare,
    })
    .strict(),
  z
    .object({
      op: z.literal('dither'),
      algorithm: z.enum(['atkinson', 'floyd-steinberg']).default('atkinson'),
      palette: z.array(hex).min(2).max(16),
      /** Block size in pixels: the picture is dithered at 1/block size and the pixels are shown square. */
      block: z.number().int().min(1).max(16).default(1),
    })
    .strict(),
  z
    .object({
      op: z.literal('riso'),
      paper: hex.default('#f1ead8'),
      /** Ink density: a real drum never lays down 100 % of the pigment. */
      opacity: z.number().min(0.3).max(1).default(0.9),
      inks: z
        .array(
          z
            .object({
              color: hex,
              /** Which plane of the picture this ink prints. */
              source: z.enum(['luma', 'red', 'green', 'blue', 'saturation']).default('luma'),
              invert: z.boolean().default(true),
              lo: unit.default(0),
              hi: unit.default(1),
              gamma: z.number().min(0.2).max(4).default(1),
              screen: z.enum(['solid', 'grain', 'halftone']).default('halftone'),
              /** Dot pitch (halftone) or grain size (grain), in pixels at the reference width. */
              cell: z.number().min(3).max(40).default(8),
              angle: z.number().min(-180).max(180).default(15),
              /** Misregistration of this ink against the paper, in pixels at the reference width. */
              offset: pair.default([0, 0]),
            })
            .strict(),
        )
        .min(1)
        .max(3),
      seed: z.number().int().optional(),
    })
    .strict(),
  z
    .object({
      op: z.literal('grain'),
      amount: z.number().min(0).max(1),
      size: z.number().min(0.5).max(8).default(1.2),
      seed: z.number().int().optional(),
    })
    .strict(),
  z
    .object({
      op: z.literal('vignette'),
      strength: unit.default(0.5),
      /** Where the darkening starts, as a share of the half-diagonal. */
      radius: z.number().min(0).max(1.5).default(0.55),
      softness: z.number().min(0.05).max(1.5).default(0.6),
      color: hex.default('#000000'),
    })
    .strict(),
  z.object({ op: z.literal('blur'), sigma: z.number().min(0.2).max(60) }).strict(),
  z
    .object({
      op: z.literal('sharpen'),
      amount: z.number().min(0).max(4).default(0.8),
      sigma: z.number().min(0.3).max(10).default(1.2),
    })
    .strict(),
  z
    .object({
      op: z.literal('mask'),
      shape: z.enum(['circle', 'ellipse', 'roundrect', 'path']).default('ellipse'),
      /** An SVG path in `viewBox` coordinates (default 0 0 100 100), stretched over the picture. */
      d: z.string().optional(),
      viewBox: z.string().default('0 0 100 100'),
      /** For roundrect: corner radius as a share of the shorter side. */
      radius: unit.default(0.12),
      feather: z.number().min(0).max(80).default(0),
    })
    .strict()
    .refine((m) => m.shape !== 'path' || !!m.d, { message: 'a path mask needs d' }),
  z
    .object({
      op: z.literal('cutout'),
      /** How far (RGB distance, 0 to 441) a pixel may be from the ground colour and still be ground. */
      tolerance: z.number().min(2).max(250).default(32),
      /** How far a smooth ground may drift (a studio gradient or a shadow's fade): 0 holds it to one colour. */
      drift: z.number().min(0).max(0.5).default(0.14),
      /** Open and close the matte by this many pixels: specks and spurs go, pinholes fill. */
      cleanup: z.number().min(0).max(20).default(2),
      keepLargest: z.boolean().default(true),
      /** Also clear ground seen through the subject (a handle, a loop). */
      holes: z.boolean().default(false),
      /** Pull the edge in by about this many pixels, to lose the halo of the ground. */
      choke: z.number().min(0).max(20).default(0.8),
      feather: z.number().min(0).max(40).default(1),
      shadow: z
        .object({
          dx: z.number().default(6),
          dy: z.number().default(9),
          blur: z.number().min(0).max(80).default(10),
          opacity: unit.default(0.35),
          color: hex.default('#000000'),
        })
        .strict()
        .optional(),
      /** White keyline around the subject in pixels, like the margin of a paper cut-out. */
      keyline: z.number().min(0).max(60).default(0),
      keylineColor: hex.default('#ffffff'),
    })
    .strict(),
  z
    .object({
      op: z.literal('lightLeak'),
      stops: z.array(hex).min(1).max(5),
      shape: z.enum(['linear', 'radial']).default('radial'),
      angle: z.number().min(-180).max(180).default(20),
      centre: z.tuple([z.number(), z.number()]).default([0.9, 0.1]),
      radius: z.number().min(0.05).max(2).default(0.6),
      blend: z.enum(['soft-light', 'screen', 'overlay', 'multiply']).default('soft-light'),
      opacity: unit.default(0.7),
      /** Above 1 the fade is softer toward the far end. */
      falloff: z.number().min(0.5).max(4).optional(),
    })
    .strict()
    .refine((l) => !l.stops.some(risk), { message: 'a light leak is warm amber or orange, not saturated red: lower the red stop' }),
  z
    .object({
      op: z.literal('paper'),
      /** A file (or an earlier recipe's output) to multiply in; without one a seeded fibre texture is made. */
      texture: z.string().optional(),
      amount: unit.default(0.35),
      seed: z.number().int().optional(),
    })
    .strict(),
] as const;

export const stepSchema = z.discriminatedUnion('op', steps) as unknown as z.ZodType<Step>;

export type PrepareInput = Partial<{ low: number; high: number; gamma: number; autoGamma: number; local: number; localRadius: number; sharpen: number }>;

export type Step =
  | ({ op: 'crop' } & { x?: number; y?: number; w?: number; h?: number; focus?: [number, number]; aspect?: string | number; zoom: number })
  | { op: 'resize'; width?: number; height?: number }
  | { op: 'levels'; black: number; white: number; gamma: number }
  | { op: 'contrast'; amount: number }
  | { op: 'grayscale' }
  | { op: 'inkAlpha'; low: number; high: number; fill: string; invert: boolean }
  | { op: 'seamless'; feather: number }
  | { op: 'duotone'; shadow: string; highlight: string }
  | { op: 'tritone'; shadow: string; mid: string; highlight: string }
  | { op: 'tone'; preset: 'sepia' | 'selenium'; strength: number }
  | { op: 'cyanotype'; paper?: string }
  | { op: 'posterize'; levels: number }
  | { op: 'threshold'; level: number; ink: string; paper: string }
  | {
      op: 'engraving';
      lines: number;
      spacing?: number;
      angle: number;
      ink: string;
      paper: string;
      gamma: number;
      minWidth: number;
      maxWidth: number;
      wave: number;
      crossFrom: number;
      crossAngle: number;
      ss: number;
      prepare?: false | PrepareInput;
    }
  | {
      op: 'halftone';
      cells: number;
      cell?: number;
      mode: 'mono' | 'cmyk';
      angle: number;
      angles: [number, number, number, number];
      ink: string;
      paper: string;
      gain: number;
      ss: number;
      prepare?: false | PrepareInput;
    }
  | { op: 'dither'; algorithm: 'atkinson' | 'floyd-steinberg'; palette: string[]; block: number }
  | {
      op: 'riso';
      paper: string;
      opacity: number;
      seed?: number;
      inks: {
        color: string;
        source: 'luma' | 'red' | 'green' | 'blue' | 'saturation';
        invert: boolean;
        lo: number;
        hi: number;
        gamma: number;
        screen: 'solid' | 'grain' | 'halftone';
        cell: number;
        angle: number;
        offset: [number, number];
      }[];
    }
  | { op: 'grain'; amount: number; size: number; seed?: number }
  | { op: 'vignette'; strength: number; radius: number; softness: number; color: string }
  | { op: 'blur'; sigma: number }
  | { op: 'sharpen'; amount: number; sigma: number }
  | { op: 'mask'; shape: 'circle' | 'ellipse' | 'roundrect' | 'path'; d?: string; viewBox: string; radius: number; feather: number }
  | {
      op: 'cutout';
      tolerance: number;
      drift: number;
      cleanup: number;
      keepLargest: boolean;
      holes: boolean;
      choke: number;
      feather: number;
      shadow?: { dx: number; dy: number; blur: number; opacity: number; color: string };
      keyline: number;
      keylineColor: string;
    }
  | {
      op: 'lightLeak';
      stops: string[];
      shape: 'linear' | 'radial';
      angle: number;
      centre: [number, number];
      radius: number;
      blend: 'soft-light' | 'screen' | 'overlay' | 'multiply';
      opacity: number;
      falloff?: number;
    }
  | { op: 'paper'; texture?: string; amount: number; seed?: number };

/** Pictures ship as WebP only (owner, 2026-12-07): the smallest broadly supported format, with alpha for cut-outs. */
export const FORMATS = ['webp'] as const;
export type Format = (typeof FORMATS)[number];

const output = z
  .object({
    /** Repo-relative path without extension: `public/medschools/plate`. Widths add `-<w>`. */
    path: z.string().regex(/^(public|features)\/[\w./-]+$/, 'output path must start with public/ or features/'),
    widths: z.array(z.number().int().min(16).max(8000)).min(1),
    /** WebP only; a picture with alpha keeps it in the WebP. */
    formats: z.array(z.enum(FORMATS)).min(1).optional(),
    quality: z
      .object({ webp: z.number().int().min(1).max(100), alpha: z.number().int().min(1).max(100) })
      .partial()
      .optional(),
  })
  .strict();

export const recipeSchema = z
  .object({
    id: z.string().regex(/^[a-z0-9][a-z0-9-]*$/),
    /** The `--as` path the source was fetched under. */
    source: z.string().regex(/^(public|features)\/[\w./-]+$/),
    /** The width the step sizes are written for. */
    width: z.number().int().min(64).max(8000).default(1280),
    seed: z.number().int().default(1),
    steps: z.array(stepSchema).min(1),
    outputs: z.array(output).min(1),
  })
  .strict();

export type Recipe = {
  id: string;
  source: string;
  width: number;
  seed: number;
  steps: Step[];
  outputs: z.infer<typeof output>[];
};

/** Steps whose sizes are in pixels: they have to come after a resize, or "9 px" would mean nothing. */
export const PIXEL_OPS = new Set(['engraving', 'halftone', 'dither', 'riso', 'grain', 'blur', 'sharpen', 'mask', 'cutout']);

/** Validate a parsed recipe file. Returns the recipes, or throws one error naming every problem. */
export function validateRecipes(json: unknown, file = 'recipes'): Recipe[] {
  const problems: string[] = [];
  if (!Array.isArray(json)) throw new Error(`${file}: a recipe file is a JSON array`);
  const out: Recipe[] = [];
  const ids = new Set<string>();
  json.forEach((raw, i) => {
    const label = `${file}[${i}]${typeof raw?.id === 'string' ? ` (${raw.id})` : ''}`;
    const parsed = recipeSchema.safeParse(raw);
    if (!parsed.success) {
      for (const issue of parsed.error.issues) problems.push(`${label}: ${issue.path.join('.') || '(root)'}: ${issue.message}`);
      return;
    }
    const recipe = parsed.data as unknown as Recipe;
    if (ids.has(recipe.id)) problems.push(`${label}: duplicate id`);
    ids.add(recipe.id);
    const resizeAt = recipe.steps.findIndex((s) => s.op === 'resize');
    recipe.steps.forEach((step, at) => {
      if (PIXEL_OPS.has(step.op) && (resizeAt === -1 || resizeAt > at)) {
        problems.push(`${label}: steps.${at}: ${step.op} works in pixels and needs a resize step before it`);
      }
    });
    const paths = new Set<string>();
    for (const o of recipe.outputs) {
      if (paths.has(o.path)) problems.push(`${label}: outputs: ${o.path} listed twice`);
      paths.add(o.path);
      if (new Set(o.widths).size !== o.widths.length) problems.push(`${label}: outputs: ${o.path} repeats a width`);
    }
    out.push(recipe);
  });
  if (problems.length) throw new Error(problems.join('\n'));
  return out;
}

/** The file name of one output: `plate.webp` for a single width, `plate-640.webp` for several. */
export function outputFile(o: { path: string; widths: number[] }, width: number, format: Format): string {
  return `${o.path}${o.widths.length > 1 ? `-${width}` : ''}.${format}`;
}

/** What the step did, in the words of the CREDITS Changes column. */
function describe(step: Step): string {
  switch (step.op) {
    case 'crop':
      return 'cropped';
    case 'resize':
      return 'resized';
    case 'levels':
      return 'levels adjusted';
    case 'contrast':
      return `contrast ${step.amount}`;
    case 'grayscale':
      return 'greyscale';
    case 'inkAlpha':
      return `${step.invert ? 'light' : 'ink'} moved to the alpha channel (${step.low} to ${step.high}, printed solid ${step.fill})`;
    case 'seamless':
      return 'made seamless (offset by half and cross-faded, so it tiles)';
    case 'duotone':
      return `duotone ${step.shadow}/${step.highlight}`;
    case 'tritone':
      return `tritone ${step.shadow}/${step.mid}/${step.highlight}`;
    case 'tone':
      return `${step.preset} tone`;
    case 'cyanotype':
      return 'cyanotype';
    case 'posterize':
      return `posterized to ${step.levels} levels`;
    case 'threshold':
      return `threshold ${step.level}`;
    case 'engraving':
      return `engraving line screen ${step.spacing ? `${step.spacing}px` : `${step.lines} lines across`} at ${step.angle} degrees${step.crossFrom < 1 ? ' with cross-hatched shadows' : ''}`;
    case 'halftone':
      return step.mode === 'cmyk' ? `CMYK halftone ${step.cells} dots across at ${step.angles.join('/')} degrees` : `halftone ${step.cells} dots across at ${step.angle} degrees`;
    case 'dither':
      return `${step.algorithm} dither to ${step.palette.length} colours`;
    case 'riso':
      return `riso ${step.inks.map((i) => i.color).join(' + ')}`;
    case 'grain':
      return `grain ${step.amount}`;
    case 'vignette':
      return 'vignette';
    case 'blur':
      return `blur ${step.sigma}`;
    case 'sharpen':
      return 'sharpened';
    case 'mask':
      return `${step.shape} mask`;
    case 'cutout':
      return `cut out${step.shadow ? ' with drop shadow' : ''}${step.keyline > 0 ? ' and keyline' : ''}`;
    case 'lightLeak':
      return `light leak ${step.stops.join('/')}`;
    case 'paper':
      return 'paper texture';
  }
}

/** "cropped, duotone #1c1410/#e3cf9f, grain 0.12", with a final "resized and encoded as AVIF, WebP and JPEG". */
export function describeChanges(recipe: Recipe, output: Recipe['outputs'][number]): string {
  const parts: string[] = [];
  for (const step of recipe.steps) {
    const text = describe(step);
    if (!parts.includes(text)) parts.push(text);
  }
  const formats = (output.formats ?? ['webp']).map((f) => f.toUpperCase());
  return `${parts.join(', ')}; encoded as ${formats.join(', ')} at ${output.widths.join(', ')} px. Recipe \`${recipe.id}\``;
}
