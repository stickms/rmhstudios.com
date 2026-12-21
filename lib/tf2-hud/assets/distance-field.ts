/**
 * Materials with `$distancealpha`: a small texture holds the distance to a shape's edge, and the shader
 * cuts the shape out of the base texture with a soft edge, an outline and a drop shadow. TF2 draws the
 * shaped backgrounds of its HUD this way (health, ammo, the timer, the flag panel, the win panel).
 * SDK `vertexlit_and_unlit_generic_ps2x.fxc` (`#if DISTANCEALPHA`), baked once into the texture here.
 */

import { clamp, lerp } from '@/lib/core/math';
import { normaliseMaterialPath } from './vmt';

export interface Pixels {
  width: number;
  height: number;
  data: Uint8ClampedArray;
}

export interface DistanceField {
  /** The texture with the distances (its alpha), extension-less under `materials/`; absent: the base texture. */
  mask?: string;
  /** The mask's alpha at which the shape starts and is whole. */
  edge: [number, number];
  /** Where the outline starts, is whole, stops being whole and ends. */
  outline?: { color: number[]; alpha: number; from: [number, number]; to: [number, number] };
  /** The shadow: its offset in texture coordinates and the distances over which it fades in. */
  glow?: { color: number[]; alpha: number; from: number; to: number; dx: number; dy: number };
}

const isOn = (v: string | undefined) => !!v && Number(v) !== 0;

/**
 * The shader narrows soft edges as the screen grows (`max(0.5, max(1024 / w, 768 / h))`). One value for
 * every size, a 1080p screen's, so a texture is baked once.
 */
const RES_SCALE = 768 / 1080;
const narrow = (at: number, mid: number) => clamp(mid + RES_SCALE * (at - mid), 0.05, 0.99);

/** What the material's `$distancealpha` parameters say, or null without them. */
export function distanceFieldOf(params: ReadonlyMap<string, string>): DistanceField | null {
  if (!isOn(params.get('$distancealpha'))) return null;
  const num = (key: string, fallback = 0) => {
    const v = Number.parseFloat(params.get(key) ?? '');
    return Number.isFinite(v) ? v : fallback;
  };
  const color = (key: string) => {
    const v = (params.get(key)?.match(/-?\d*\.?\d+/g) ?? []).map(Number);
    return v.length >= 3 ? v.slice(0, 3) : [0, 0, 0];
  };
  let edge: [number, number] = [0.5, 0.5];
  if (isOn(params.get('$softedges'))) {
    edge = [num('$edgesoftnessend', 0.5), num('$edgesoftnessstart', 0.5)];
    if (isOn(params.get('$scaleedgesoftnessbasedonscreenres'))) {
      const mid = (edge[0] + edge[1]) / 2;
      edge = [narrow(edge[0], mid), narrow(edge[1], mid)];
    }
  }
  const from: [number, number] = [num('$outlinestart0'), num('$outlinestart1')];
  const to: [number, number] = [num('$outlineend0'), num('$outlineend1')];
  if (isOn(params.get('$scaleoutlinesoftnessbasedonscreenres'))) {
    from[1] = narrow(from[1], (from[0] + from[1]) / 2);
    to[1] = narrow(to[1], (to[0] + to[1]) / 2);
  }
  const mask = isOn(params.get('$distancealphafromdetail')) ? params.get('$detail') : undefined;
  return {
    ...(mask ? { mask: normaliseMaterialPath(mask) } : {}),
    edge,
    ...(isOn(params.get('$outline'))
      ? { outline: { color: color('$outlinecolor'), alpha: num('$outlinealpha', 1), from, to } }
      : {}),
    ...(isOn(params.get('$glow'))
      ? {
          glow: {
            color: color('$glowcolor'),
            alpha: num('$glowalpha', 1),
            from: num('$glowstart'),
            to: num('$glowend'),
            dx: num('$glowx'),
            dy: num('$glowy'),
          },
        }
      : {}),
  };
}

/** HLSL's `smoothstep`, which also runs downwards when `b < a`. */
function smoothstep(a: number, b: number, x: number): number {
  if (a === b) return x >= a ? 1 : 0;
  const t = clamp((x - a) / (b - a), 0, 1);
  return t * t * (3 - 2 * t);
}

/** Bilinear, clamped at the borders: channel `c` of `p` at `u, v` (0–1). */
function sample(p: Pixels, u: number, v: number, c: number): number {
  const x = clamp(u * p.width - 0.5, 0, p.width - 1);
  const y = clamp(v * p.height - 0.5, 0, p.height - 1);
  const x0 = Math.floor(x);
  const y0 = Math.floor(y);
  const x1 = Math.min(x0 + 1, p.width - 1);
  const y1 = Math.min(y0 + 1, p.height - 1);
  const at = (i: number, j: number) => p.data[(j * p.width + i) * 4 + c];
  return lerp(lerp(at(x0, y0), at(x1, y0), x - x0), lerp(at(x0, y1), at(x1, y1), x - x0), y - y0) / 255;
}

const GAMMA = 2.2;
/** The mask is drawn at this many times its size, so an edge stays sharp on a large screen. */
const UPSCALE = 2;
const MAX_SIDE = 512;

/** The base texture cut to the shape in `mask`, with the outline and the shadow. */
export function bakeDistanceField(base: Pixels, mask: Pixels, field: DistanceField): Pixels {
  const k = Math.max(1, Math.min(UPSCALE, MAX_SIDE / Math.max(mask.width, mask.height)));
  const width = Math.round(mask.width * k);
  const height = Math.round(mask.height * k);
  const data = new Uint8ClampedArray(width * height * 4);
  const { edge, outline, glow } = field;
  for (let y = 0, i = 0; y < height; y++) {
    const v = (y + 0.5) / height;
    for (let x = 0; x < width; x++, i += 4) {
      const u = (x + 0.5) / width;
      const d = sample(mask, u, v, 3);
      const line = outline
        ? smoothstep(outline.from[0], outline.from[1], d) * smoothstep(outline.to[1], outline.to[0], d)
        : 0;
      const shape = smoothstep(edge[0], edge[1], d);
      const shadow = glow ? smoothstep(glow.from, glow.to, sample(mask, u + glow.dx, v + glow.dy, 3)) : 0;
      // The shader works in linear light, and so do the colours the material names.
      for (let c = 0; c < 3; c++) {
        let light = sample(base, u, v, c) ** GAMMA;
        if (outline) light = lerp(light, outline.color[c], line);
        if (glow) light = lerp(glow.color[c] * shadow, light, shape);
        data[i + c] = 255 * light ** (1 / GAMMA);
      }
      let alpha = sample(base, u, v, 3);
      if (outline) alpha = lerp(alpha, outline.alpha, line);
      alpha *= shape;
      if (glow) alpha = lerp(glow.alpha * shadow, alpha, shape);
      data[i + 3] = 255 * alpha;
    }
  }
  return { width, height, data };
}
