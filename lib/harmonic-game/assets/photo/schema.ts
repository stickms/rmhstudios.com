/**
 * Schemas for the photographic material pipeline (H7.1, architecture.md §9.1):
 *  - `sources.json` — committed; pins every CC0 source file by URL + SHA-256 and holds the recipe
 *    that turns a set into one Harmonic material (read by scripts/harmonic/build-assets.ts);
 *  - `photo/index.json` — the built channel's index (material name → MaterialInfo overrides),
 *    fetched by the client (client/photo.ts).
 * Pure: no DOM, no Node.
 */
import { z } from 'zod';

/** Metres → Source units (inches). `unitsPerRepeat` = metres × this, so textures have real-world size. */
export const UNITS_PER_METRE = 39.37;

export const PHOTO_PROVIDERS = ['polyhaven', 'ambientcg'] as const;
export const CC0 = 'CC0-1.0';

const sha256 = z.string().regex(/^[a-f0-9]{64}$/, 'sha256 must be 64 lowercase hex digits');
const rgb = z.tuple([z.number().min(0).max(4), z.number().min(0).max(4), z.number().min(0).max(4)]);

/** One pinned source file: a direct image, or an entry inside a provider zip. */
export const fileRefSchema = z.object({
  url: z.string().url(),
  /** SHA-256 of the downloaded bytes (the zip, for `entry`). A mismatch fails the build. */
  sha256,
  /** For a zip: the entry whose name ends with this. */
  entry: z.string().optional(),
});
export type FileRef = z.infer<typeof fileRefSchema>;

export const setSchema = z.object({
  provider: z.enum(PHOTO_PROVIDERS),
  /** The provider's asset id (`rusty_metal_05`, `PaintedMetal010`). */
  id: z.string().min(1),
  /** Where a human can see it (and its licence). */
  page: z.string().url(),
  author: z.string().min(1),
  license: z.literal(CC0),
  /** The provider's licence statement the CC0 claim rests on. */
  licenseUrl: z.string().url(),
  resolution: z.enum(['1k', '2k']),
  /** Physical size in metres the provider states for one tile (Poly Haven), if any. */
  tileMetres: z.number().positive().optional(),
  diffuse: fileRefSchema,
  normal: fileRefSchema.extend({ convention: z.enum(['gl', 'dx']) }),
  rough: fileRefSchema.optional(),
  ao: fileRefSchema.optional(),
});
export type PhotoSet = z.infer<typeof setSchema>;

const maskSchema = z.object({
  /** The set the mask is measured on. */
  set: z.string(),
  /** `rust`: how orange the albedo is (r − b); `luma`: brightness; `ao`: the AO map. */
  from: z.enum(['rust', 'luma', 'ao']),
  low: z.number().min(0).max(1),
  high: z.number().min(0).max(1),
  invert: z.boolean().optional(),
});

export const recipeSchema = z.object({
  /** Metres one texture repeat spans → `unitsPerRepeat = sizeMetres × 39.37`. */
  sizeMetres: z.number().positive(),
  tint: rgb.optional(),
  saturation: z.number().min(0).max(3).optional(),
  brightness: z.number().min(0).max(3).optional(),
  contrast: z.number().min(0).max(3).optional(),
  /** 0..1: how much the set's AO darkens the albedo. */
  aoStrength: z.number().min(0).max(1).optional(),
  normalStrength: z.number().min(0).max(4).optional(),
  /** Roughness gain applied around 0.5 (>1 = more contrast). */
  roughScale: z.number().min(0).max(3).optional(),
  /** Wrap-around shift (fractions of a tile) — tiling is kept. */
  offset: z.tuple([z.number().min(0).max(1), z.number().min(0).max(1)]).optional(),
  /** Non-tiling crop (fractions); use only for a set that need not repeat. */
  crop: z
    .object({
      x: z.number().min(0).max(1),
      y: z.number().min(0).max(1),
      size: z.number().min(0.05).max(1),
    })
    .optional(),
  /** Blend a second set under this one, through a mask (a peeling-paint look). */
  composite: z
    .object({
      under: z.string(),
      underTint: rgb.optional(),
      mask: maskSchema,
    })
    .optional(),
  /** Welded/bolted panel seams: `panels` per tile edge, V-grooves `widthPx` wide (H7.1b). */
  seams: z
    .object({
      panels: z.number().int().min(1).max(16),
      widthPx: z.number().min(1).max(32),
      /** 0..1 albedo darkening at the groove's centre. */
      depth: z.number().min(0).max(1),
      /** Normal tilt across the groove (0..2). */
      bevel: z.number().min(0).max(2),
    })
    .optional(),
  /** Env-reflection strength 0..1 (MaterialInfo.envmask). */
  envmask: z.number().min(0).max(1).optional(),
});
export type PhotoRecipe = z.infer<typeof recipeSchema>;

export const materialSourceSchema = z.object({
  /** Key into `sets`. */
  set: z.string(),
  recipe: recipeSchema,
});
export type MaterialSource = z.infer<typeof materialSourceSchema>;

export const sourcesSchema = z.object({
  v: z.literal(1),
  sets: z.record(z.string(), setSchema),
  /** Harmonic material name (`harmonic/steel_plate`) → its source and recipe. */
  materials: z.record(z.string(), materialSourceSchema),
});
export type PhotoSources = z.infer<typeof sourcesSchema>;

/** Every set a material needs: its own, its composite's `under` and its mask's set. */
export function setsNeeded(m: MaterialSource): string[] {
  const out = new Set([m.set]);
  if (m.recipe.composite) {
    out.add(m.recipe.composite.under);
    out.add(m.recipe.composite.mask.set);
  }
  return [...out];
}

const texRef = z.object({
  id: z.string().regex(/^[a-f0-9]{40}$/),
  w: z.number().int().positive(),
  h: z.number().int().positive(),
});

/** One material's overrides in `photo/index.json` — the fields of `MaterialInfo` the photo set fills. */
export const photoEntrySchema = z.object({
  texture: texRef.extend({ alpha: z.boolean() }),
  normal: texRef,
  rough: texRef.optional(),
  color: z.tuple([z.number(), z.number(), z.number()]),
  unitsPerRepeat: z.number().positive(),
  envmask: z.number().min(0).max(1).optional(),
  /** `polyhaven:rusty_metal_05` (+ `+…` for a composite). */
  source: z.string(),
});
export type PhotoEntry = z.infer<typeof photoEntrySchema>;

export const photoIndexSchema = z.object({
  v: z.literal(1),
  materials: z.record(z.string(), photoEntrySchema),
});
export type PhotoIndex = z.infer<typeof photoIndexSchema>;
