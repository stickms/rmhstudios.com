/**
 * The pixel effects behind `pnpm shelf:build`: plain functions over a float RGBA image, no sharp, no clock and no
 * `Math.random`, so a recipe gives the same bytes every time (tested against a tiny fixture in
 * lib/__tests__/shelf-images-effects.test.ts).
 *
 * `Img.px` holds straight (not premultiplied) RGBA, every channel 0 to 255 as a float, so a chain of steps does not
 * collect rounding until the encoder. Sizes in the parameters are in pixels of the image the step is given: the
 * renderer scales the recipe's sizes before it calls in.
 */

import { clamp, lerp } from '../../lib/core/math';

export type Img = { w: number; h: number; px: Float32Array };
export type RGB = [number, number, number];

const clampTo = (v: number, lo = 0, hi = 255) => clamp(v, lo, hi);
const smooth = (e0: number, e1: number, x: number) => {
  const t = clampTo((x - e0) / (e1 - e0 || 1e-9), 0, 1);
  return t * t * (3 - 2 * t);
};

export function hexToRgb(hex: string): RGB {
  let h = hex.replace('#', '');
  if (h.length === 3) h = [...h].map((c) => c + c).join('');
  const n = parseInt(h, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

export const newImg = (w: number, h: number): Img => ({ w, h, px: new Float32Array(w * h * 4) });

export function fromRaw(raw: ArrayLike<number>, w: number, h: number, channels: 3 | 4): Img {
  const img = newImg(w, h);
  for (let i = 0, n = w * h; i < n; i += 1) {
    img.px[i * 4] = raw[i * channels] as number;
    img.px[i * 4 + 1] = raw[i * channels + 1] as number;
    img.px[i * 4 + 2] = raw[i * channels + 2] as number;
    img.px[i * 4 + 3] = channels === 4 ? (raw[i * channels + 3] as number) : 255;
  }
  return img;
}

export function toRaw(img: Img): Uint8Array {
  const out = new Uint8Array(img.px.length);
  for (let i = 0; i < out.length; i += 1) out[i] = Math.round(clampTo(img.px[i] as number));
  return out;
}

export const hasAlpha = (img: Img): boolean => {
  for (let i = 3; i < img.px.length; i += 4) if ((img.px[i] as number) < 254.5) return true;
  return false;
};

const cloneImg = (img: Img): Img => ({ w: img.w, h: img.h, px: new Float32Array(img.px) });

/** Rec. 709 luma of an sRGB pixel, 0 to 255. */
export function lumaPlane(img: Img): Float32Array {
  const n = img.w * img.h;
  const out = new Float32Array(n);
  for (let i = 0; i < n; i += 1) {
    out[i] = 0.2126 * (img.px[i * 4] as number) + 0.7152 * (img.px[i * 4 + 1] as number) + 0.0722 * (img.px[i * 4 + 2] as number);
  }
  return out;
}

/* ---------------------------------- randomness ---------------------------------- */

/** mulberry32: a 32-bit seeded generator, uniform in [0, 1). */
export function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Unit-variance Gaussian noise (Box-Muller), seeded. */
function gaussianPlane(w: number, h: number, seed: number): Float32Array {
  const r = rng(seed);
  const out = new Float32Array(w * h);
  for (let i = 0; i < out.length; i += 2) {
    const u = Math.max(r(), 1e-12);
    const v = r();
    const m = Math.sqrt(-2 * Math.log(u));
    out[i] = m * Math.cos(2 * Math.PI * v);
    if (i + 1 < out.length) out[i + 1] = m * Math.sin(2 * Math.PI * v);
  }
  return out;
}

/* ------------------------------------ planes ------------------------------------- */

/** Separable Gaussian blur of one plane, edges clamped. */
export function blurPlane(src: Float32Array, w: number, h: number, sigma: number): Float32Array {
  if (sigma < 0.05) return Float32Array.from(src);
  const radius = Math.max(1, Math.ceil(sigma * 3));
  const kernel = new Float32Array(radius * 2 + 1);
  let sum = 0;
  for (let i = -radius; i <= radius; i += 1) {
    const v = Math.exp(-(i * i) / (2 * sigma * sigma));
    kernel[i + radius] = v;
    sum += v;
  }
  for (let i = 0; i < kernel.length; i += 1) kernel[i] = (kernel[i] as number) / sum;
  const tmp = new Float32Array(w * h);
  const out = new Float32Array(w * h);
  for (let y = 0; y < h; y += 1) {
    const row = y * w;
    for (let x = 0; x < w; x += 1) {
      let acc = 0;
      for (let k = -radius; k <= radius; k += 1) {
        const xx = x + k < 0 ? 0 : x + k >= w ? w - 1 : x + k;
        acc += (src[row + xx] as number) * (kernel[k + radius] as number);
      }
      tmp[row + x] = acc;
    }
  }
  for (let y = 0; y < h; y += 1) {
    for (let x = 0; x < w; x += 1) {
      let acc = 0;
      for (let k = -radius; k <= radius; k += 1) {
        const yy = y + k < 0 ? 0 : y + k >= h ? h - 1 : y + k;
        acc += (tmp[yy * w + x] as number) * (kernel[k + radius] as number);
      }
      out[y * w + x] = acc;
    }
  }
  return out;
}

function sample(plane: Float32Array, w: number, h: number, x: number, y: number): number {
  const xf = clampTo(x - 0.5, 0, w - 1);
  const yf = clampTo(y - 0.5, 0, h - 1);
  const x0 = Math.floor(xf);
  const y0 = Math.floor(yf);
  const x1 = Math.min(w - 1, x0 + 1);
  const y1 = Math.min(h - 1, y0 + 1);
  const fx = xf - x0;
  const fy = yf - y0;
  const a = lerp(plane[y0 * w + x0] as number, plane[y0 * w + x1] as number, fx);
  const b = lerp(plane[y1 * w + x0] as number, plane[y1 * w + x1] as number, fx);
  return lerp(a, b, fy);
}

/** The plane shifted by (dx, dy) pixels, edges filled with `fill`. */
function shiftPlane(src: Float32Array, w: number, h: number, dx: number, dy: number, fill = 0): Float32Array {
  const out = new Float32Array(w * h);
  const whole = Number.isInteger(dx) && Number.isInteger(dy);
  for (let y = 0; y < h; y += 1) {
    for (let x = 0; x < w; x += 1) {
      const sx = x - dx;
      const sy = y - dy;
      if (sx < 0 || sy < 0 || sx > w - 1 || sy > h - 1) out[y * w + x] = fill;
      else out[y * w + x] = whole ? (src[sy * w + sx] as number) : sample(src, w, h, sx + 0.5, sy + 0.5);
    }
  }
  return out;
}

/* ------------------------------------- tone ------------------------------------- */

function mapChannels(img: Img, fn: (v: number) => number): Img {
  const out = cloneImg(img);
  for (let i = 0; i < out.px.length; i += 4) {
    out.px[i] = fn(out.px[i] as number);
    out.px[i + 1] = fn(out.px[i + 1] as number);
    out.px[i + 2] = fn(out.px[i + 2] as number);
  }
  return out;
}

export function levels(img: Img, black: number, white: number, gamma: number): Img {
  const span = Math.max(1, white - black);
  const lut = new Float32Array(256);
  for (let v = 0; v < 256; v += 1) lut[v] = 255 * Math.pow(clampTo((v - black) / span, 0, 1), 1 / gamma);
  return mapChannels(img, (v) => lut[Math.round(clampTo(v))] as number);
}

/** An S-curve about mid grey: positive amounts steepen the middle, negative flatten it. */
export function contrast(img: Img, amount: number): Img {
  return mapChannels(img, (v) => {
    const x = clampTo(v / 255, 0, 1);
    if (amount >= 0) {
      const s = x < 0.5 ? 0.5 * Math.pow(2 * x, 1 + amount * 1.6) : 1 - 0.5 * Math.pow(2 * (1 - x), 1 + amount * 1.6);
      return s * 255;
    }
    return 255 * lerp(x, x * x * (3 - 2 * x), amount);
  });
}

export function grayscale(img: Img): Img {
  const out = cloneImg(img);
  const l = lumaPlane(img);
  for (let i = 0; i < l.length; i += 1) {
    out.px[i * 4] = out.px[i * 4 + 1] = out.px[i * 4 + 2] = l[i] as number;
  }
  return out;
}

/** A 256-step colour ramp through evenly spaced stops. */
function ramp(stops: RGB[]): Float32Array {
  const lut = new Float32Array(256 * 3);
  for (let i = 0; i < 256; i += 1) {
    const t = (i / 255) * (stops.length - 1);
    const k = Math.min(stops.length - 2, Math.floor(t));
    const f = t - k;
    for (let c = 0; c < 3; c += 1) {
      lut[i * 3 + c] = lerp((stops[k] as RGB)[c] as number, (stops[k + 1] as RGB)[c] as number, f);
    }
  }
  return lut;
}

/** Gradient map: luma picks the colour from a ramp. Alpha is kept. */
export function gradientMap(img: Img, stops: RGB[], strength = 1): Img {
  const lut = ramp(stops.length === 1 ? [stops[0] as RGB, stops[0] as RGB] : stops);
  const out = cloneImg(img);
  const l = lumaPlane(img);
  for (let i = 0; i < l.length; i += 1) {
    const idx = Math.round(clampTo(l[i] as number)) * 3;
    for (let c = 0; c < 3; c += 1) out.px[i * 4 + c] = lerp(l[i] as number, lut[idx + c] as number, strength);
  }
  return out;
}

export const TONES = {
  sepia: ['#241408', '#946b43', '#f4e7c9'],
  selenium: ['#141018', '#65566a', '#ece6e6'],
  cyanotype: ['#031a33', '#1c5a92', '#dcecf1'],
} as const;

export function posterize(img: Img, levelCount: number): Img {
  const step = 255 / (levelCount - 1);
  return mapChannels(img, (v) => Math.round(clampTo(v) / step) * step);
}

export function threshold(img: Img, level: number, ink: RGB, paper: RGB): Img {
  const out = cloneImg(img);
  const l = lumaPlane(img);
  for (let i = 0; i < l.length; i += 1) {
    const t = smooth(level - 0.75, level + 0.75, l[i] as number);
    for (let c = 0; c < 3; c += 1) out.px[i * 4 + c] = lerp(ink[c] as number, paper[c] as number, t);
  }
  return out;
}

/* ------------------------------ screens: dots and lines ------------------------------ */

/**
 * Round-dot screen of a darkness plane (0 to 1): dots on a rotated square grid, area following darkness. Each dot is
 * sized from the blurred darkness at its own centre, so it is a clean circle, and its edge is anti-aliased analytically.
 * Returns coverage 0 to 1.
 */
export function dotScreen(dark: Float32Array, w: number, h: number, cell: number, angleDeg: number, gamma = 1): Float32Array {
  const smoothDark = blurPlane(dark, w, h, cell * 0.45);
  const a = (angleDeg * Math.PI) / 180;
  const cos = Math.cos(a);
  const sin = Math.sin(a);
  const out = new Float32Array(w * h);
  const rFull = cell * Math.SQRT1_2;
  for (let y = 0; y < h; y += 1) {
    for (let x = 0; x < w; x += 1) {
      const px = x + 0.5;
      const py = y + 0.5;
      const u = px * cos + py * sin;
      const v = -px * sin + py * cos;
      const i0 = Math.floor(u / cell);
      const j0 = Math.floor(v / cell);
      let cov = 0;
      for (let dj = -1; dj <= 1; dj += 1) {
        for (let di = -1; di <= 1; di += 1) {
          const cu = (i0 + di + 0.5) * cell;
          const cv = (j0 + dj + 0.5) * cell;
          const dist = Math.hypot(u - cu, v - cv);
          if (dist > rFull + 1) continue;
          const d = Math.pow(clampTo(sample(smoothDark, w, h, cu * cos - cv * sin, cu * sin + cv * cos), 0, 1), gamma);
          // Area of the dot follows darkness; past the point the dots touch they swell to cover the cell.
          const r = d <= Math.PI / 4 ? cell * Math.sqrt(d / Math.PI) : lerp(cell / 2, rFull, (d - Math.PI / 4) / (1 - Math.PI / 4));
          const c = clampTo(r - dist + 0.5, 0, 1);
          if (c > cov) cov = c;
        }
      }
      out[y * w + x] = cov;
    }
  }
  return out;
}

/**
 * Line screen of a darkness plane: parallel lines whose width follows the tone under the line's own centre, so every
 * line is one continuous stroke of smoothly varying weight. Returns coverage 0 to 1.
 */
export function lineScreen(
  dark: Float32Array,
  w: number,
  h: number,
  spacing: number,
  angleDeg: number,
  gamma: number,
  minWidth: number,
  wave: number,
): Float32Array {
  const smoothDark = blurPlane(dark, w, h, spacing * 0.5);
  const a = (angleDeg * Math.PI) / 180;
  // The lines run along (cos a, sin a); `n` is the unit normal that counts lines.
  const nx = -Math.sin(a);
  const ny = Math.cos(a);
  const out = new Float32Array(w * h);
  for (let y = 0; y < h; y += 1) {
    for (let x = 0; x < w; x += 1) {
      const px = x + 0.5;
      const py = y + 0.5;
      const along = px * Math.cos(a) + py * Math.sin(a);
      const ripple = wave > 0 ? wave * spacing * Math.sin(along / (spacing * 3.2)) : 0;
      const u = px * nx + py * ny + ripple;
      const k = Math.round(u / spacing);
      const dist = Math.abs(u - k * spacing);
      // Sample the tone on the line's own centre line, not under this pixel.
      const off = k * spacing - u;
      const d = Math.pow(clampTo(sample(smoothDark, w, h, px + nx * off, py + ny * off), 0, 1), gamma);
      const half = (Math.max(minWidth, d) * spacing) / 2;
      out[y * w + x] = clampTo(half - dist + 0.5, 0, 1);
    }
  }
  return out;
}

const inkOnPaper = (img: Img, cov: Float32Array, ink: RGB, paper: RGB): Img => {
  const out = cloneImg(img);
  for (let i = 0; i < cov.length; i += 1) {
    const c = cov[i] as number;
    for (let ch = 0; ch < 3; ch += 1) out.px[i * 4 + ch] = lerp(paper[ch] as number, ink[ch] as number, c);
  }
  return out;
};

const darkness = (img: Img): Float32Array => {
  const l = lumaPlane(img);
  for (let i = 0; i < l.length; i += 1) l[i] = 1 - (l[i] as number) / 255;
  return l;
};

export function halftone(img: Img, cell: number, angle: number, ink: RGB, paper: RGB, gamma: number): Img {
  return inkOnPaper(img, dotScreen(darkness(img), img.w, img.h, cell, angle, gamma), ink, paper);
}

export function engraving(
  img: Img,
  p: { spacing: number; angle: number; gamma: number; minWidth: number; wave: number },
  ink: RGB,
  paper: RGB,
): Img {
  return inkOnPaper(img, lineScreen(darkness(img), img.w, img.h, p.spacing, p.angle, p.gamma, p.minWidth, p.wave), ink, paper);
}

/* --------------------------------------- dither --------------------------------------- */

/**
 * Error-diffusion dither to a palette read as a tone ramp (the colours are sorted dark to light and the picture's luma
 * picks a position along it). `block` makes the dither coarse: it runs at 1/block size and the pixels are shown square.
 */
export function dither(img: Img, palette: RGB[], algorithm: 'atkinson' | 'floyd-steinberg', block: number): Img {
  const ramp = [...palette].sort(
    (a, b) => 0.2126 * a[0] + 0.7152 * a[1] + 0.0722 * a[2] - (0.2126 * b[0] + 0.7152 * b[1] + 0.0722 * b[2]),
  );
  const levelsMax = ramp.length - 1;
  const bw = Math.max(1, Math.ceil(img.w / block));
  const bh = Math.max(1, Math.ceil(img.h / block));
  const l = lumaPlane(img);
  const v = new Float32Array(bw * bh);
  for (let y = 0; y < bh; y += 1) {
    for (let x = 0; x < bw; x += 1) {
      let acc = 0;
      let n = 0;
      for (let yy = y * block; yy < Math.min(img.h, (y + 1) * block); yy += 1) {
        for (let xx = x * block; xx < Math.min(img.w, (x + 1) * block); xx += 1) {
          acc += l[yy * img.w + xx] as number;
          n += 1;
        }
      }
      v[y * bw + x] = (acc / n / 255) * levelsMax;
    }
  }
  const q = new Uint8Array(bw * bh);
  const add = (x: number, y: number, e: number) => {
    if (x >= 0 && x < bw && y < bh) v[y * bw + x] = (v[y * bw + x] as number) + e;
  };
  for (let y = 0; y < bh; y += 1) {
    const ltr = algorithm === 'atkinson' || y % 2 === 0;
    for (let s = 0; s < bw; s += 1) {
      const x = ltr ? s : bw - 1 - s;
      const dir = ltr ? 1 : -1;
      const old = v[y * bw + x] as number;
      const level = Math.min(levelsMax, Math.max(0, Math.round(old)));
      q[y * bw + x] = level;
      const err = old - level;
      if (algorithm === 'atkinson') {
        const e = err / 8;
        add(x + 1, y, e);
        add(x + 2, y, e);
        add(x - 1, y + 1, e);
        add(x, y + 1, e);
        add(x + 1, y + 1, e);
        add(x, y + 2, e);
      } else {
        add(x + dir, y, (err * 7) / 16);
        add(x - dir, y + 1, (err * 3) / 16);
        add(x, y + 1, (err * 5) / 16);
        add(x + dir, y + 1, err / 16);
      }
    }
  }
  const out = cloneImg(img);
  for (let y = 0; y < img.h; y += 1) {
    for (let x = 0; x < img.w; x += 1) {
      const colour = ramp[q[Math.floor(y / block) * bw + Math.floor(x / block)] as number] as RGB;
      const i = (y * img.w + x) * 4;
      out.px[i] = colour[0];
      out.px[i + 1] = colour[1];
      out.px[i + 2] = colour[2];
    }
  }
  return out;
}

/* ----------------------------------------- riso ----------------------------------------- */

export type RisoInk = {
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
};

function sourcePlane(img: Img, source: RisoInk['source']): Float32Array {
  const n = img.w * img.h;
  if (source === 'luma') return Float32Array.from(lumaPlane(img), (v) => v / 255);
  const out = new Float32Array(n);
  for (let i = 0; i < n; i += 1) {
    const r = img.px[i * 4] as number;
    const g = img.px[i * 4 + 1] as number;
    const b = img.px[i * 4 + 2] as number;
    out[i] =
      source === 'red' ? r / 255 : source === 'green' ? g / 255 : source === 'blue' ? b / 255 : (Math.max(r, g, b) - Math.min(r, g, b)) / 255;
  }
  return out;
}

/** Roughly uniform 0..1 noise with a grain of `sigma` pixels: blurred Gaussian noise pushed through its own CDF. */
function grainNoise(w: number, h: number, seed: number, sigma: number): Float32Array {
  const g = blurPlane(gaussianPlane(w, h, seed), w, h, sigma);
  let mean = 0;
  for (const v of g) mean += v;
  mean /= g.length;
  let varSum = 0;
  for (const v of g) varSum += (v - mean) * (v - mean);
  const sd = Math.sqrt(varSum / g.length) || 1;
  // Logistic approximation of the normal CDF.
  return Float32Array.from(g, (v) => 1 / (1 + Math.exp((-1.702 * (v - mean)) / sd)));
}

/**
 * Riso print: each ink is a separate plane (its own tone range, screen and offset) laid on the paper by multiplying,
 * so overlaps go darker the way two drums do, the paper shows through the grain and the plates sit a little off
 * register.
 */
export function riso(img: Img, paper: RGB, opacity: number, inks: RisoInk[], seed: number): Img {
  const { w, h } = img;
  const out = newImg(w, h);
  const paperTooth = grainNoise(w, h, seed + 900, 0.7);
  for (let i = 0; i < w * h; i += 1) {
    const tooth = 1 + (((paperTooth[i] as number) - 0.5) * 0.045);
    out.px[i * 4] = (paper[0] as number) * tooth;
    out.px[i * 4 + 1] = (paper[1] as number) * tooth;
    out.px[i * 4 + 2] = (paper[2] as number) * tooth;
    out.px[i * 4 + 3] = img.px[i * 4 + 3] as number;
  }
  inks.forEach((ink, k) => {
    const src = sourcePlane(img, ink.source);
    const tone = new Float32Array(w * h);
    const span = Math.max(1e-3, ink.hi - ink.lo);
    for (let i = 0; i < tone.length; i += 1) {
      const s = ink.invert ? 1 - (src[i] as number) : (src[i] as number);
      tone[i] = Math.pow(clampTo((s - ink.lo) / span, 0, 1), ink.gamma);
    }
    let cov: Float32Array;
    if (ink.screen === 'halftone') cov = dotScreen(tone, w, h, ink.cell, ink.angle, 1);
    else if (ink.screen === 'grain') {
      // Stochastic screen: grain pulls the tone about, so mid-tones print as an uneven, granular fill with the paper
      // showing through, and shadows and lights stay near-solid, as on a drum that never inks perfectly evenly.
      const noise = grainNoise(w, h, seed + 17 * (k + 1), 0.65);
      cov = new Float32Array(w * h);
      for (let i = 0; i < cov.length; i += 1) {
        const t = tone[i] as number;
        cov[i] = smooth(0.2, 0.8, t + ((t > 0.5 ? 1 - t : t) * 2) * ((noise[i] as number) - 0.5) * 1.6 + (t - 0.5) * 0.35);
      }
    } else cov = tone;
    if (ink.offset[0] !== 0 || ink.offset[1] !== 0) cov = shiftPlane(cov, w, h, ink.offset[0], ink.offset[1]);
    // Ink never lies perfectly: a slow unevenness in density, and pinholes.
    const uneven = grainNoise(w, h, seed + 313 * (k + 1), Math.max(6, w / 90));
    const color = hexToRgb(ink.color);
    for (let i = 0; i < cov.length; i += 1) {
      const density = (cov[i] as number) * opacity * (0.95 + 0.1 * (uneven[i] as number));
      for (let c = 0; c < 3; c += 1) {
        out.px[i * 4 + c] = (out.px[i * 4 + c] as number) * (1 - density * (1 - (color[c] as number) / 255));
      }
    }
  });
  return out;
}

/* ------------------------------------- grain, light, finish ------------------------------------- */

/**
 * Film grain: one monochrome noise plane (the same value in R, G and B, so no colour speckle), blurred to the grain
 * size and renormalised to unit variance so `amount` means the same at every size, then weighted to the mid-tones the
 * way silver grain is. Amount 0.1 is about 6 levels of standard deviation.
 */
export function grain(img: Img, amount: number, size: number, seed: number): Img {
  const { w, h } = img;
  const raw = blurPlane(gaussianPlane(w, h, seed), w, h, Math.max(0.01, size * 0.55));
  let sum = 0;
  let sq = 0;
  for (const v of raw) {
    sum += v;
    sq += v * v;
  }
  const mean = sum / raw.length;
  const sd = Math.sqrt(Math.max(1e-9, sq / raw.length - mean * mean));
  const out = cloneImg(img);
  const l = lumaPlane(img);
  for (let i = 0; i < raw.length; i += 1) {
    const lum = (l[i] as number) / 255;
    const weight = 0.4 + 0.6 * 4 * lum * (1 - lum);
    const n = (((raw[i] as number) - mean) / sd) * amount * 60 * weight;
    out.px[i * 4] = (out.px[i * 4] as number) + n;
    out.px[i * 4 + 1] = (out.px[i * 4 + 1] as number) + n;
    out.px[i * 4 + 2] = (out.px[i * 4 + 2] as number) + n;
  }
  return out;
}

export function vignette(img: Img, strength: number, radius: number, softness: number, color: RGB): Img {
  const out = cloneImg(img);
  const { w, h } = img;
  for (let y = 0; y < h; y += 1) {
    for (let x = 0; x < w; x += 1) {
      const nx = ((x + 0.5) / w - 0.5) * 2;
      const ny = ((y + 0.5) / h - 0.5) * 2;
      const d = Math.hypot(nx, ny) / Math.SQRT2;
      const t = smooth(radius, radius + softness, d) * strength;
      const i = (y * w + x) * 4;
      for (let c = 0; c < 3; c += 1) out.px[i + c] = lerp(out.px[i + c] as number, color[c] as number, t);
    }
  }
  return out;
}

export function blur(img: Img, sigma: number): Img {
  const out = newImg(img.w, img.h);
  for (let c = 0; c < 4; c += 1) {
    const plane = new Float32Array(img.w * img.h);
    for (let i = 0; i < plane.length; i += 1) plane[i] = img.px[i * 4 + c] as number;
    const b = blurPlane(plane, img.w, img.h, sigma);
    for (let i = 0; i < b.length; i += 1) out.px[i * 4 + c] = b[i] as number;
  }
  return out;
}

export function sharpen(img: Img, amount: number, sigma: number): Img {
  const soft = blur(img, sigma);
  const out = cloneImg(img);
  for (let i = 0; i < out.px.length; i += 4) {
    for (let c = 0; c < 3; c += 1) {
      out.px[i + c] = (img.px[i + c] as number) + amount * ((img.px[i + c] as number) - (soft.px[i + c] as number));
    }
  }
  return out;
}

type BlendMode = 'soft-light' | 'screen' | 'overlay' | 'multiply';

function blendChannel(base: number, top: number, mode: BlendMode): number {
  switch (mode) {
    case 'multiply':
      return base * top;
    case 'screen':
      return 1 - (1 - base) * (1 - top);
    case 'overlay':
      return base < 0.5 ? 2 * base * top : 1 - 2 * (1 - base) * (1 - top);
    case 'soft-light': {
      const d = base <= 0.25 ? ((16 * base - 12) * base + 4) * base : Math.sqrt(base);
      return top <= 0.5 ? base - (1 - 2 * top) * base * (1 - base) : base + (2 * top - 1) * (d - base);
    }
  }
}

/** A coloured gradient laid over the picture with a blend mode: the warm bloom at a film edge. */
export function lightLeak(
  img: Img,
  p: { stops: RGB[]; shape: 'linear' | 'radial'; angle: number; centre: [number, number]; radius: number; blend: BlendMode; opacity: number },
): Img {
  const out = cloneImg(img);
  const { w, h } = img;
  const a = (p.angle * Math.PI) / 180;
  const stops = p.stops.length === 1 ? [p.stops[0] as RGB, p.stops[0] as RGB] : p.stops;
  const lut = ramp(stops);
  for (let y = 0; y < h; y += 1) {
    for (let x = 0; x < w; x += 1) {
      let t: number;
      if (p.shape === 'radial') {
        const dx = ((x + 0.5) / w - p.centre[0]) * (w / Math.max(w, h));
        const dy = ((y + 0.5) / h - p.centre[1]) * (h / Math.max(w, h));
        t = Math.hypot(dx, dy) / p.radius;
      } else {
        t = ((((x + 0.5) / w - 0.5) * Math.cos(a) + ((y + 0.5) / h - 0.5) * Math.sin(a)) / p.radius + 0.5);
      }
      const strength = Math.pow(1 - smooth(0, 1, t), 1.3) * p.opacity;
      if (strength <= 0.001) continue;
      const li = Math.round(clampTo(t, 0, 1) * 255) * 3;
      const i = (y * w + x) * 4;
      for (let c = 0; c < 3; c += 1) {
        const base = clampTo(out.px[i + c] as number) / 255;
        const top = (lut[li + c] as number) / 255;
        out.px[i + c] = lerp(base, blendChannel(base, top, p.blend), strength) * 255;
      }
    }
  }
  return out;
}

/** A seeded fibre-paper plane, mean 1: fine tooth, soft blotches and short pale and dark fibres. */
export function fibrePlane(w: number, h: number, seed: number): Float32Array {
  const tooth = blurPlane(gaussianPlane(w, h, seed), w, h, 0.8);
  const blotch = blurPlane(gaussianPlane(w, h, seed + 1), w, h, Math.max(4, w / 40));
  const plane = new Float32Array(w * h);
  const norm = (arr: Float32Array) => {
    let s = 0;
    let q = 0;
    for (const v of arr) {
      s += v;
      q += v * v;
    }
    const m = s / arr.length;
    return { m, sd: Math.sqrt(Math.max(1e-9, q / arr.length - m * m)) };
  };
  const nt = norm(tooth);
  const nb = norm(blotch);
  for (let i = 0; i < plane.length; i += 1) {
    plane[i] = 1 + (((tooth[i] as number) - nt.m) / nt.sd) * 0.035 + (((blotch[i] as number) - nb.m) / nb.sd) * 0.03;
  }
  const r = rng(seed + 2);
  const fibres = Math.round((w * h) / 1800);
  for (let f = 0; f < fibres; f += 1) {
    let x = r() * w;
    let y = r() * h;
    const ang = r() * Math.PI * 2;
    const len = 5 + r() * 18;
    const tone = r() < 0.5 ? -0.05 : 0.04;
    for (let s = 0; s < len; s += 1) {
      const xi = Math.round(x);
      const yi = Math.round(y);
      if (xi >= 0 && xi < w && yi >= 0 && yi < h) plane[yi * w + xi] = (plane[yi * w + xi] as number) + tone;
      x += Math.cos(ang + s * 0.05);
      y += Math.sin(ang + s * 0.05);
    }
  }
  return plane;
}

/** Multiply a texture plane (mean about 1) into the picture: paper tooth under the ink. */
export function multiplyTexture(img: Img, plane: Float32Array, amount: number): Img {
  const out = cloneImg(img);
  for (let i = 0; i < plane.length; i += 1) {
    const f = 1 + ((plane[i] as number) - 1) * amount * 3;
    out.px[i * 4] = (out.px[i * 4] as number) * f;
    out.px[i * 4 + 1] = (out.px[i * 4 + 1] as number) * f;
    out.px[i * 4 + 2] = (out.px[i * 4 + 2] as number) * f;
  }
  return out;
}

/* ------------------------------------ masks and cut-outs ------------------------------------ */

/** Analytic alpha for the plain shapes (anti-aliased signed distance); a path mask is rasterised by the renderer. */
export function shapeMask(w: number, h: number, shape: 'circle' | 'ellipse' | 'roundrect', radius: number): Float32Array {
  const out = new Float32Array(w * h);
  const cx = w / 2;
  const cy = h / 2;
  const short = Math.min(w, h);
  for (let y = 0; y < h; y += 1) {
    for (let x = 0; x < w; x += 1) {
      const dx = x + 0.5 - cx;
      const dy = y + 0.5 - cy;
      let sd: number;
      if (shape === 'circle') sd = Math.hypot(dx, dy) - short / 2;
      else if (shape === 'ellipse') {
        // First-order distance to an ellipse: good to a fraction of a pixel except very close to the axes' ends.
        const k0 = Math.hypot(dx / (w / 2), dy / (h / 2));
        const k1 = Math.hypot(dx / ((w / 2) * (w / 2)), dy / ((h / 2) * (h / 2)));
        sd = k1 > 1e-9 ? (k0 * (k0 - 1)) / k1 : -Math.min(w, h) / 2;
      } else {
        const r = radius * short;
        const qx = Math.abs(dx) - (w / 2 - r);
        const qy = Math.abs(dy) - (h / 2 - r);
        sd = Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - r;
      }
      out[y * w + x] = clampTo(0.5 - sd, 0, 1);
    }
  }
  return out;
}

/** Multiply the picture's alpha by a 0..1 plane, softened by `feather` pixels. */
export function applyAlpha(img: Img, alpha: Float32Array, feather: number): Img {
  const out = cloneImg(img);
  const a = feather > 0 ? blurPlane(alpha, img.w, img.h, feather) : alpha;
  for (let i = 0; i < a.length; i += 1) out.px[i * 4 + 3] = (out.px[i * 4 + 3] as number) * clampTo(a[i] as number, 0, 1);
  return out;
}

/**
 * Cut-out: alpha from a luma threshold. `keep: 'dark'` keeps an object on a pale ground, 'light' an object on a dark
 * one. With `fill` only the ground that touches the picture's edge is removed, so a highlight inside the object stays
 * opaque; `matteBlur` smooths the luma the matte is read from (the colours are untouched).
 */
export function cutout(
  img: Img,
  thresholdLevel: number,
  keep: 'dark' | 'light',
  feather: number,
  fill = true,
  matteBlur = 0,
  choke = 0,
): Img {
  const { w, h } = img;
  const l = matteBlur > 0 ? blurPlane(lumaPlane(img), w, h, matteBlur) : lumaPlane(img);
  // 1 where a pixel belongs to the ground (the side that is not kept).
  const ground = new Uint8Array(l.length);
  for (let i = 0; i < l.length; i += 1) {
    const light = (l[i] as number) >= thresholdLevel;
    ground[i] = (keep === 'dark' ? light : !light) ? 1 : 0;
  }
  let removed: Uint8Array = ground;
  if (fill) {
    removed = new Uint8Array(l.length);
    const queue = new Int32Array(l.length);
    let head = 0;
    let tail = 0;
    const seed = (i: number) => {
      if (ground[i] === 1 && removed[i] === 0) {
        removed[i] = 1;
        queue[tail++] = i;
      }
    };
    for (let x = 0; x < w; x += 1) {
      seed(x);
      seed((h - 1) * w + x);
    }
    for (let y = 0; y < h; y += 1) {
      seed(y * w);
      seed(y * w + w - 1);
    }
    while (head < tail) {
      const i = queue[head++] as number;
      const x = i % w;
      if (x > 0) seed(i - 1);
      if (x < w - 1) seed(i + 1);
      if (i >= w) seed(i - w);
      if (i < l.length - w) seed(i + w);
    }
  }
  const alpha = new Float32Array(l.length);
  for (let i = 0; i < l.length; i += 1) alpha[i] = removed[i] === 1 ? 0 : 1;
  if (choke > 0) {
    // Pull the edge in by about `choke` pixels, so no halo of the old ground is left on the rim.
    const soft = blurPlane(alpha, w, h, choke);
    for (let i = 0; i < alpha.length; i += 1) alpha[i] = smooth(0.55, 0.95, soft[i] as number);
  }
  return applyAlpha(img, alpha, feather);
}

/* ------------------------------------------ geometry ------------------------------------------ */

/** Crop to a fractional rectangle, or to an aspect ratio about a focal point at a zoom. */
export function cropRect(
  srcW: number,
  srcH: number,
  p: { x?: number; y?: number; w?: number; h?: number; focus?: [number, number]; aspect?: string | number; zoom: number },
): { left: number; top: number; width: number; height: number } {
  if (p.w !== undefined && p.h !== undefined) {
    const left = Math.round((p.x ?? 0) * srcW);
    const top = Math.round((p.y ?? 0) * srcH);
    return {
      left,
      top,
      width: Math.max(1, Math.min(srcW - left, Math.round(p.w * srcW))),
      height: Math.max(1, Math.min(srcH - top, Math.round(p.h * srcH))),
    };
  }
  let ratio = srcW / srcH;
  if (typeof p.aspect === 'number') ratio = p.aspect;
  else if (typeof p.aspect === 'string') {
    const [a, b] = p.aspect.split(':').map(Number) as [number, number];
    ratio = a / b;
  }
  let width = srcW;
  let height = srcW / ratio;
  if (height > srcH) {
    height = srcH;
    width = srcH * ratio;
  }
  width = Math.max(1, Math.round(width / p.zoom));
  height = Math.max(1, Math.round(height / p.zoom));
  const [fx, fy] = p.focus ?? [0.5, 0.5];
  const left = Math.round(clampTo(fx * srcW - width / 2, 0, srcW - width));
  const top = Math.round(clampTo(fy * srcH - height / 2, 0, srcH - height));
  return { left, top, width, height };
}

export function cropImg(img: Img, rect: { left: number; top: number; width: number; height: number }): Img {
  const out = newImg(rect.width, rect.height);
  for (let y = 0; y < rect.height; y += 1) {
    const from = ((rect.top + y) * img.w + rect.left) * 4;
    out.px.set(img.px.subarray(from, from + rect.width * 4), y * rect.width * 4);
  }
  return out;
}
