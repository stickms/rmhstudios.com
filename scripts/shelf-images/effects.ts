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

/* ------------------------------ tone preparation for screens ------------------------------ */

export type Prepare = {
  /** Percentile (0..100) of the luma histogram that becomes black, and the one that becomes white. */
  low: number;
  high: number;
  /** Extra gamma after the stretch; above 1 lightens. `auto` below pulls the median toward the middle instead. */
  gamma: number;
  /** 0..1: how far the median is pulled to mid grey after the stretch (0 leaves the tone alone). */
  autoGamma: number;
  /** Local contrast (CLAHE-like): amount 0..1, and the window as a share of the width. */
  local: number;
  localRadius: number;
  /** Unsharp amount at about one screen line, so fine detail survives the screening. */
  sharpen: number;
};

export const PREPARE_DEFAULTS: Prepare = { low: 1, high: 99, gamma: 1, autoGamma: 0.9, local: 0.45, localRadius: 0.06, sharpen: 0.5 };

/** Add a luma delta to every colour channel, so contrast moves without a colour shift. */
function addLuma(img: Img, target: Float32Array): Img {
  const out = cloneImg(img);
  const l = lumaPlane(img);
  for (let i = 0; i < l.length; i += 1) {
    const d = (target[i] as number) - (l[i] as number);
    out.px[i * 4] = (out.px[i * 4] as number) + d;
    out.px[i * 4 + 1] = (out.px[i * 4 + 1] as number) + d;
    out.px[i * 4 + 2] = (out.px[i * 4 + 2] as number) + d;
  }
  return out;
}

/** Stretch so the `low` and `high` percentiles of the luma land on black and white; optionally centre the median. */
export function autoLevels(img: Img, low: number, high: number, gamma = 1, autoGamma = 0): Img {
  const l = lumaPlane(img);
  const hist = new Uint32Array(256);
  let n = 0;
  for (let i = 0; i < l.length; i += 1) {
    if ((img.px[i * 4 + 3] as number) < 128) continue;
    hist[Math.round(clampTo(l[i] as number))] = (hist[Math.round(clampTo(l[i] as number))] as number) + 1;
    n += 1;
  }
  const pct = (p: number) => {
    const goal = (p / 100) * n;
    let acc = 0;
    for (let v = 0; v < 256; v += 1) {
      acc += hist[v] as number;
      if (acc >= goal) return v;
    }
    return 255;
  };
  const black = pct(low);
  const white = Math.max(black + 8, pct(high));
  let g = gamma;
  if (autoGamma > 0) {
    // Where the median lands after the stretch, and the gamma that would put it at 0.5.
    const med = clampTo((pct(50) - black) / (white - black), 0.05, 0.95);
    const want = Math.log(med) / Math.log(0.5);
    g *= Math.pow(clampTo(want, 0.6, 1.7), autoGamma);
  }
  return levels(img, black, white, g);
}

/**
 * CLAHE-like local contrast on luma: the picture's own local mean is kept, and each neighbourhood is stretched toward a
 * common spread, with the stretch capped so flat areas do not turn into noise. `amount` blends it in.
 */
export function localContrast(img: Img, sigma: number, amount: number, limit = 2.6): Img {
  if (amount <= 0) return img;
  const l = lumaPlane(img);
  const mean = blurPlane(l, img.w, img.h, sigma);
  const dev = new Float32Array(l.length);
  for (let i = 0; i < l.length; i += 1) dev[i] = ((l[i] as number) - (mean[i] as number)) ** 2;
  const sd = blurPlane(dev, img.w, img.h, sigma);
  const target = 48;
  const out = new Float32Array(l.length);
  for (let i = 0; i < l.length; i += 1) {
    const gain = lerp(1, clampTo(target / (Math.sqrt(sd[i] as number) + 6), 1, limit), amount);
    out[i] = clampTo((mean[i] as number) + ((l[i] as number) - (mean[i] as number)) * gain, 0, 255);
  }
  return addLuma(img, out);
}

/** The prepare stage in front of a screen: levels at the percentiles, gamma, local contrast, then a fine unsharp. */
export function prepareTone(img: Img, p: Prepare, lineSigma: number): Img {
  let out = autoLevels(img, p.low, p.high, p.gamma, p.autoGamma);
  out = localContrast(out, Math.max(4, img.w * p.localRadius), p.local);
  if (p.sharpen > 0) {
    const l = lumaPlane(out);
    const soft = blurPlane(l, img.w, img.h, Math.max(0.6, lineSigma));
    const sharp = new Float32Array(l.length);
    for (let i = 0; i < l.length; i += 1) sharp[i] = clampTo((l[i] as number) + p.sharpen * ((l[i] as number) - (soft[i] as number)), 0, 255);
    out = addLuma(out, sharp);
  }
  return out;
}

/* ------------------------------ screens: dots and lines ------------------------------ */

/** Area covered by a disc radius `r` (cell = 1) once four neighbouring discs of that radius overlap: a LUT, built once. */
let unionLut: { r: Float32Array; a: Float32Array } | null = null;
function unionArea(): { r: Float32Array; a: Float32Array } {
  if (unionLut) return unionLut;
  const rs: number[] = [];
  const as: number[] = [];
  const N = 80;
  for (let k = 0; k <= 40; k += 1) {
    const r = 0.45 + (k / 40) * (0.7072 - 0.45);
    let hit = 0;
    for (let j = 0; j < N; j += 1) {
      for (let i = 0; i < N; i += 1) {
        const x = (i + 0.5) / N;
        const y = (j + 0.5) / N;
        if (x * x + y * y < r * r || (1 - x) ** 2 + y * y < r * r || x * x + (1 - y) ** 2 < r * r || (1 - x) ** 2 + (1 - y) ** 2 < r * r) hit += 1;
      }
    }
    rs.push(r);
    as.push(hit / (N * N));
  }
  unionLut = { r: Float32Array.from(rs), a: Float32Array.from(as) };
  return unionLut;
}

/** Dot radius, in cells, that gives printed area `a` (0..1): a true circle until the dots touch, then to full cover. */
function radiusForArea(a: number): number {
  if (a <= 0) return 0;
  if (a <= 0.62) return Math.sqrt(a / Math.PI);
  const { r, a: areas } = unionArea();
  if (a >= 0.995) return 0.7072;
  for (let k = 1; k < areas.length; k += 1) {
    if ((areas[k] as number) >= a) {
      const t = (a - (areas[k - 1] as number)) / Math.max(1e-6, (areas[k] as number) - (areas[k - 1] as number));
      return lerp(r[k - 1] as number, r[k] as number, t);
    }
  }
  return 0.7072;
}

export type DotOptions = {
  /** Dot pitch in pixels. */
  cell: number;
  angle: number;
  /** Dot gain: the share of extra midtone area the ink spreads to (0.1 = a 50 % dot prints as about 60 %). */
  gain?: number;
  /** Smallest dot that is printed, in pixels of radius: highlights keep a small clean dot, not a speck of nothing. */
  minRadius?: number;
  /** Supersampling per axis; the screen is drawn at ss times the size and averaged down. */
  ss?: number;
};

/**
 * Round-dot screen of a darkness plane (0 to 1), anti-aliased by supersampling. Dots sit on a rotated square lattice;
 * each dot's size is read from the tone at its own centre, so it is a clean circle. Area follows darkness through a
 * dot-gain curve; past the point the dots touch they keep growing until the shadow is solid, leaving small round
 * holes at the lattice corners the way a real plate closes up. Returns coverage 0 to 1.
 */
export function dotScreen(dark: Float32Array, w: number, h: number, o: DotOptions): Float32Array {
  const { cell, angle } = o;
  const gain = o.gain ?? 0.1;
  const ss = Math.max(1, Math.round(o.ss ?? 3));
  const minArea = Math.PI * ((o.minRadius ?? 0.7) / cell) ** 2;
  const smoothDark = blurPlane(dark, w, h, cell * 0.4);
  const a = (angle * Math.PI) / 180;
  const cos = Math.cos(a);
  const sin = Math.sin(a);
  // Lattice extent in the rotated frame.
  const us = [0, w, 0, w].map((x, k) => x * cos + [0, 0, h, h][k]! * sin);
  const vs = [0, w, 0, w].map((x, k) => -x * sin + [0, 0, h, h][k]! * cos);
  const I0 = Math.floor(Math.min(...us) / cell) - 1;
  const J0 = Math.floor(Math.min(...vs) / cell) - 1;
  const nI = Math.ceil(Math.max(...us) / cell) + 2 - I0;
  const nJ = Math.ceil(Math.max(...vs) / cell) + 2 - J0;
  const radius = new Float32Array(nI * nJ);
  for (let j = 0; j < nJ; j += 1) {
    for (let i = 0; i < nI; i += 1) {
      const cu = (I0 + i) * cell;
      const cv = (J0 + j) * cell;
      const d = clampTo(sample(smoothDark, w, h, cu * cos - cv * sin, cu * sin + cv * cos), 0, 1);
      let area = 0;
      if (d >= 0.012) {
        area = clampTo(d + gain * 4 * d * (1 - d), 0, 1);
        area = area >= 0.975 ? 1 : Math.max(area, minArea);
      }
      radius[j * nI + i] = radiusForArea(area) * cell;
    }
  }
  const out = new Float32Array(w * h);
  const inv = 1 / ss;
  const total = ss * ss;
  for (let y = 0; y < h; y += 1) {
    for (let x = 0; x < w; x += 1) {
      let hits = 0;
      for (let sy = 0; sy < ss; sy += 1) {
        for (let sx = 0; sx < ss; sx += 1) {
          const px = x + (sx + 0.5) * inv;
          const py = y + (sy + 0.5) * inv;
          const u = px * cos + py * sin;
          const v = -px * sin + py * cos;
          const fi = Math.floor(u / cell);
          const fj = Math.floor(v / cell);
          let hit = false;
          for (let dj = 0; dj < 2 && !hit; dj += 1) {
            for (let di = 0; di < 2; di += 1) {
              const r = radius[(fj + dj - J0) * nI + (fi + di - I0)] as number;
              if (r <= 0) continue;
              const du = u - (fi + di) * cell;
              const dv = v - (fj + dj) * cell;
              if (du * du + dv * dv < r * r) {
                hit = true;
                break;
              }
            }
          }
          if (hit) hits += 1;
        }
      }
      out[y * w + x] = hits / total;
    }
  }
  return out;
}

export type LineOptions = {
  spacing: number;
  angle: number;
  gamma: number;
  /** Narrowest and widest line, as shares of the spacing. */
  minWidth: number;
  maxWidth: number;
  /** Sideways sway of the lines, in spacings. */
  wave: number;
  /** Tone (0..1 darkness) beyond which a crossing set of lines is added; 1 or more switches the cross-hatch off. */
  crossFrom: number;
  /** Direction of the crossing set, in degrees from the main one. */
  crossAngle: number;
  ss?: number;
};

/**
 * Line screen of a darkness plane: parallel lines whose width follows the tone under the line's own centre, drawn with
 * supersampled edges so every line is one continuous stroke of smoothly varying weight. In the deepest shadows a second
 * set crosses the first (cross-hatch). Returns coverage 0 to 1.
 */
export function lineScreen(dark: Float32Array, w: number, h: number, o: LineOptions): Float32Array {
  const { spacing } = o;
  const ss = Math.max(1, Math.round(o.ss ?? 3));
  const smoothDark = blurPlane(dark, w, h, spacing * 0.33);
  const out = new Float32Array(w * h);
  const sets: { cos: number; sin: number; nx: number; ny: number; cross: boolean }[] = [];
  const add = (deg: number, cross: boolean) => {
    const a = (deg * Math.PI) / 180;
    sets.push({ cos: Math.cos(a), sin: Math.sin(a), nx: -Math.sin(a), ny: Math.cos(a), cross });
  };
  add(o.angle, false);
  if (o.crossFrom < 1) add(o.angle + o.crossAngle, true);
  const inv = 1 / ss;
  const total = ss * ss;
  const half = new Float32Array(sets.length);
  for (let y = 0; y < h; y += 1) {
    for (let x = 0; x < w; x += 1) {
      const cx = x + 0.5;
      const cy = y + 0.5;
      // One tone reading per pixel and set, taken on the centre line of the nearest line.
      for (let s = 0; s < sets.length; s += 1) {
        const st = sets[s]!;
        const along = cx * st.cos + cy * st.sin;
        const ripple = o.wave > 0 ? o.wave * spacing * Math.sin(along / (spacing * 3.2)) : 0;
        const u = cx * st.nx + cy * st.ny + ripple;
        const off = Math.round(u / spacing) * spacing - u;
        const d = clampTo(sample(smoothDark, w, h, cx + st.nx * off, cy + st.ny * off), 0, 1);
        if (!st.cross) half[s] = ((o.minWidth + (o.maxWidth - o.minWidth) * Math.pow(d, o.gamma)) * spacing) / 2;
        else half[s] = d > o.crossFrom ? (Math.pow((d - o.crossFrom) / (1 - o.crossFrom), 0.8) * 0.62 * spacing) / 2 : 0;
      }
      let hits = 0;
      for (let sy = 0; sy < ss; sy += 1) {
        for (let sx = 0; sx < ss; sx += 1) {
          const px = x + (sx + 0.5) * inv;
          const py = y + (sy + 0.5) * inv;
          for (let s = 0; s < sets.length; s += 1) {
            const hw = half[s] as number;
            if (hw <= 0) continue;
            const st = sets[s]!;
            const along = px * st.cos + py * st.sin;
            const ripple = o.wave > 0 ? o.wave * spacing * Math.sin(along / (spacing * 3.2)) : 0;
            const u = px * st.nx + py * st.ny + ripple;
            if (Math.abs(u - Math.round(u / spacing) * spacing) < hw) {
              hits += 1;
              break;
            }
          }
        }
      }
      out[y * w + x] = hits / total;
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

/** The usual process inks, as they print: cyan, magenta, yellow, black. */
export const PROCESS_INKS: RGB[] = [
  [0, 158, 224],
  [226, 0, 122],
  [255, 237, 0],
  [30, 26, 24],
];

/** Classic screen angles: 45 degrees for a single ink; 15, 75, 0 and 45 for cyan, magenta, yellow, black. */
export const MONO_ANGLE = 45;
export const CMYK_ANGLES: [number, number, number, number] = [15, 75, 0, 45];

/** Separate sRGB into C, M, Y, K planes (0..1 ink amounts) with grey component replacement. */
function cmykPlanes(img: Img, gcr = 0.9): Float32Array[] {
  const n = img.w * img.h;
  const planes = [0, 1, 2, 3].map(() => new Float32Array(n));
  for (let i = 0; i < n; i += 1) {
    const r = (img.px[i * 4] as number) / 255;
    const g = (img.px[i * 4 + 1] as number) / 255;
    const b = (img.px[i * 4 + 2] as number) / 255;
    const k = (1 - Math.max(r, g, b)) * gcr;
    const rest = 1 - k;
    (planes[0] as Float32Array)[i] = clampTo((1 - r - k) / rest, 0, 1);
    (planes[1] as Float32Array)[i] = clampTo((1 - g - k) / rest, 0, 1);
    (planes[2] as Float32Array)[i] = clampTo((1 - b - k) / rest, 0, 1);
    (planes[3] as Float32Array)[i] = k;
  }
  return planes;
}

export type HalftoneParams = {
  /** Dot pitch in pixels of this image. */
  cell: number;
  /** Screen angle of the single ink (`mono`). */
  angle: number;
  /** `cmyk` screens four inks at `angles`, printed over each other. */
  mode: 'mono' | 'cmyk';
  angles: [number, number, number, number];
  ink: RGB;
  paper: RGB;
  gain: number;
  ss: number;
  /** Prepare stage in front of the screen; `null` leaves the tone as it is. */
  prepare: Prepare | null;
};

/**
 * Halftone print. The picture is prepared first (percentile levels, auto gamma, local contrast, fine unsharp) so the
 * dots carry the tone, then screened with supersampled round dots and a dot-gain curve.
 */
export function halftone(img: Img, p: HalftoneParams): Img {
  const src = p.prepare ? prepareTone(img, p.prepare, p.cell * 0.2) : img;
  const dot = (plane: Float32Array, angle: number) => dotScreen(plane, img.w, img.h, { cell: p.cell, angle, gain: p.gain, ss: p.ss });
  if (p.mode === 'mono') return inkOnPaper(img, dot(darkness(src), p.angle), p.ink, p.paper);
  const planes = cmykPlanes(src);
  const out = cloneImg(img);
  for (let i = 0; i < img.w * img.h; i += 1) {
    for (let c = 0; c < 3; c += 1) out.px[i * 4 + c] = p.paper[c] as number;
  }
  planes.forEach((plane, k) => {
    const cov = dot(plane, p.angles[k] as number);
    const ink = PROCESS_INKS[k] as RGB;
    for (let i = 0; i < cov.length; i += 1) {
      for (let c = 0; c < 3; c += 1) {
        out.px[i * 4 + c] = (out.px[i * 4 + c] as number) * (1 - (cov[i] as number) * (1 - (ink[c] as number) / 255));
      }
    }
  });
  return out;
}

export type EngravingParams = Omit<LineOptions, 'ss'> & { ss: number; prepare: Prepare | null };

/** Line-engraving print: prepared tone, then a supersampled line screen with a cross-hatch in the deepest shadows. */
export function engraving(img: Img, p: EngravingParams, ink: RGB, paper: RGB): Img {
  const src = p.prepare ? prepareTone(img, p.prepare, p.spacing * 0.45) : img;
  return inkOnPaper(img, lineScreen(darkness(src), img.w, img.h, p), ink, paper);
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
 * Riso print. The picture is levelled once, then each ink takes its own plane (a tone range of luma or a colour
 * channel), screens it flat (a coarse round-dot screen, or a clumped grain screen: blobs, never single-pixel noise),
 * and lays it on the paper by multiplying, so overlaps go darker the way two drums do. Each plate sits a little off
 * register, and each lays slightly uneven ink: a slow, low-frequency change of density, not per-pixel noise.
 */
export function riso(img: Img, paper: RGB, opacity: number, inks: RisoInk[], seed: number): Img {
  const { w, h } = img;
  const src = autoLevels(img, 1, 99, 1, 0.5);
  const out = newImg(w, h);
  // Paper tooth: faint and soft, so the sheet is not perfectly flat but nothing reads as speckle.
  const paperTooth = grainNoise(w, h, seed + 900, 1.4);
  for (let i = 0; i < w * h; i += 1) {
    const tooth = 1 + ((paperTooth[i] as number) - 0.5) * 0.025;
    out.px[i * 4] = (paper[0] as number) * tooth;
    out.px[i * 4 + 1] = (paper[1] as number) * tooth;
    out.px[i * 4 + 2] = (paper[2] as number) * tooth;
    out.px[i * 4 + 3] = img.px[i * 4 + 3] as number;
  }
  inks.forEach((ink, k) => {
    const raw = sourcePlane(src, ink.source);
    const tone = new Float32Array(w * h);
    const span = Math.max(1e-3, ink.hi - ink.lo);
    for (let i = 0; i < tone.length; i += 1) {
      const s = ink.invert ? 1 - (raw[i] as number) : (raw[i] as number);
      tone[i] = Math.pow(clampTo((s - ink.lo) / span, 0, 1), ink.gamma);
    }
    let cov: Float32Array;
    if (ink.screen === 'halftone') cov = dotScreen(tone, w, h, { cell: ink.cell, angle: ink.angle, gain: 0.06, minRadius: 0.9, ss: 3 });
    else if (ink.screen === 'grain') {
      // Stochastic screen with a coarse grain: where the (smoothed) tone beats the noise there is ink. The grain is
      // clumped to about a third of a cell, so mid-tones are blotches of ink and paper, never single dark pixels.
      const smoothTone = blurPlane(tone, w, h, Math.max(1, ink.cell * 0.35));
      const noise = grainNoise(w, h, seed + 17 * (k + 1), Math.max(1.1, ink.cell * 0.3));
      cov = new Float32Array(w * h);
      for (let i = 0; i < cov.length; i += 1) cov[i] = smooth(-0.05, 0.05, (smoothTone[i] as number) - (noise[i] as number) * 0.9 - 0.05);
    } else cov = blurPlane(tone, w, h, 0.8);
    if (ink.offset[0] !== 0 || ink.offset[1] !== 0) cov = shiftPlane(cov, w, h, ink.offset[0], ink.offset[1]);
    // Ink spreads a hair into the sheet, and never lies perfectly even: a slow change of density across the plate.
    cov = blurPlane(cov, w, h, 0.45);
    const uneven = grainNoise(w, h, seed + 313 * (k + 1), Math.max(10, w / 12));
    const color = hexToRgb(ink.color);
    for (let i = 0; i < cov.length; i += 1) {
      const density = clampTo((cov[i] as number) * opacity * (0.88 + 0.14 * (uneven[i] as number)), 0, 1);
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

/**
 * A coloured gradient laid over the picture with a blend mode: the warm bloom at a film edge. For a photographic leak
 * use a linear gradient from one edge (`angle` points the way the light travels, 0 = from the left edge), warm amber
 * stops, `screen` at low opacity and a long `radius`; `falloff` above 1 makes the fade softer at the far end.
 */
export function lightLeak(
  img: Img,
  p: {
    stops: RGB[];
    shape: 'linear' | 'radial';
    angle: number;
    centre: [number, number];
    radius: number;
    blend: BlendMode;
    opacity: number;
    falloff?: number;
  },
): Img {
  const out = cloneImg(img);
  const { w, h } = img;
  const a = (p.angle * Math.PI) / 180;
  const stops = p.stops.length === 1 ? [p.stops[0] as RGB, p.stops[0] as RGB] : p.stops;
  const lut = ramp(stops);
  const falloff = p.falloff ?? 1.3;
  for (let y = 0; y < h; y += 1) {
    for (let x = 0; x < w; x += 1) {
      let t: number;
      if (p.shape === 'radial') {
        const dx = ((x + 0.5) / w - p.centre[0]) * (w / Math.max(w, h));
        const dy = ((y + 0.5) / h - p.centre[1]) * (h / Math.max(w, h));
        t = Math.hypot(dx, dy) / p.radius;
      } else {
        // Distance from the lit edge, as a share of `radius` picture widths along the light's direction.
        const along = (x + 0.5) / w * Math.cos(a) + (y + 0.5) / h * Math.sin(a);
        const edge = Math.min(0, Math.cos(a)) + Math.min(0, Math.sin(a));
        t = (along - edge) / p.radius;
      }
      const strength = Math.pow(1 - smooth(0, 1, t), falloff) * p.opacity;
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

/** Grow (positive) or shrink (negative) a 0..1 mask by about `r` pixels, with a soft round edge. */
function morph(mask: Float32Array, w: number, h: number, r: number): Float32Array {
  if (r === 0) return mask;
  const s = Math.max(0.6, Math.abs(r));
  const soft = blurPlane(mask, w, h, s);
  // For a straight edge, the blur crosses this level `r` pixels outside (r > 0) or inside (r < 0) the edge.
  const phi = (z: number) => 1 / (1 + Math.exp(-1.702 * z));
  const level = r > 0 ? phi(-r / s) : phi(-r / s);
  const out = new Float32Array(mask.length);
  for (let i = 0; i < out.length; i += 1) out[i] = smooth(level - 0.1, level + 0.1, soft[i] as number);
  return out;
}

/** Keep the largest 4-connected region of a binary mask. */
function largestRegion(mask: Float32Array, w: number, h: number): Float32Array {
  const label = new Int32Array(w * h);
  const queue = new Int32Array(w * h);
  let best = 0;
  let bestSize = 0;
  let next = 0;
  for (let s = 0; s < mask.length; s += 1) {
    if ((mask[s] as number) < 0.5 || label[s] !== 0) continue;
    next += 1;
    let head = 0;
    let tail = 0;
    queue[tail++] = s;
    label[s] = next;
    while (head < tail) {
      const i = queue[head++] as number;
      const x = i % w;
      const nbrs = [x > 0 ? i - 1 : -1, x < w - 1 ? i + 1 : -1, i >= w ? i - w : -1, i < mask.length - w ? i + w : -1];
      for (const n of nbrs) {
        if (n >= 0 && (mask[n] as number) >= 0.5 && label[n] === 0) {
          label[n] = next;
          queue[tail++] = n;
        }
      }
    }
    if (tail > bestSize) {
      bestSize = tail;
      best = next;
    }
  }
  const out = new Float32Array(mask.length);
  for (let i = 0; i < out.length; i += 1) out[i] = label[i] === best && best !== 0 ? 1 : 0;
  return out;
}

export type CutoutParams = {
  /** How far (RGB distance, 0..441) a pixel may be from the ground colour and still count as ground. */
  tolerance: number;
  /** How much a smooth ground may drift (a studio gradient, a cast shadow's fade): the biggest colour step, as a share of `tolerance`, from one ground pixel to the next. 0 holds the ground to one colour. */
  drift: number;
  /** Open and close the mask by this many pixels: loses specks and spurs, fills pinholes. */
  cleanup: number;
  /** Keep only the biggest connected subject. */
  keepLargest: boolean;
  /** Also remove ground seen through the subject (a handle, a loop) when it matches the ground closely. */
  holes: boolean;
  /** Pull the edge in by about this many pixels, to lose the halo of the ground. */
  choke: number;
  feather: number;
  /** Paper-cut drop shadow under the subject; opacity 0 switches it off. */
  shadow: { dx: number; dy: number; blur: number; opacity: number; color: RGB };
  /** White keyline around the subject, in pixels (0 = none). */
  keyline: number;
  keylineColor: RGB;
};

const colourDist = (a: Float32Array, i: number, b: ArrayLike<number>, j: number) =>
  Math.hypot((a[i * 4] as number) - (b[j] as number), (a[i * 4 + 1] as number) - (b[j + 1] as number), (a[i * 4 + 2] as number) - (b[j + 2] as number));

/**
 * Cut-out: isolate a subject from a plain-ish ground. The ground colour is the median of the picture's border; the
 * ground is every pixel connected to the border that stays within `tolerance` of it (a slow gradient is followed, as
 * each step may be small even when the far end has drifted). The matte is then cleaned up (open/close, largest
 * subject, optional see-through holes), choked and feathered into an alpha edge, and optionally given a white keyline
 * and a soft drop shadow like a paper cut-out lifted off the sheet. Output has real alpha.
 */
export function cutout(img: Img, p: CutoutParams): Img {
  const { w, h } = img;
  const n = w * h;
  const soft = blur(img, Math.max(0.8, w / 900));
  // Ground colour: per-channel median over a 3 px ring around the border.
  const ring: number[][] = [[], [], []];
  const pushPx = (i: number) => {
    for (let c = 0; c < 3; c += 1) (ring[c] as number[]).push(soft.px[i * 4 + c] as number);
  };
  for (let x = 0; x < w; x += 1) {
    for (let r = 0; r < 3; r += 1) {
      pushPx(r * w + x);
      pushPx((h - 1 - r) * w + x);
    }
  }
  for (let y = 0; y < h; y += 1) {
    for (let r = 0; r < 3; r += 1) {
      pushPx(y * w + r);
      pushPx(y * w + w - 1 - r);
    }
  }
  const ground = ring.map((c) => [...c].sort((a, b) => a - b)[c.length >> 1] as number);
  const dist = new Float32Array(n);
  for (let i = 0; i < n; i += 1) dist[i] = colourDist(soft.px, i, ground, 0);
  const near = (i: number) => (dist[i] as number) <= p.tolerance;
  // Smooth ground that has drifted from the median colour (a studio gradient, a cast shadow's fade): a pixel with no edge
  // on it (low local gradient) and the ground's own tint (its colour minus its luma matches the ground's) is ground too.
  const gl = 0.2126 * (ground[0] as number) + 0.7152 * (ground[1] as number) + 0.0722 * (ground[2] as number);
  const driftOk = new Uint8Array(n);
  if (p.drift > 0) {
    const pxs = soft.px;
    for (let y = 1; y < h - 1; y += 1) {
      for (let x = 1; x < w - 1; x += 1) {
        const i = y * w + x;
        let gx = 0;
        let gy = 0;
        for (let c = 0; c < 3; c += 1) {
          gx += ((pxs[(i + 1) * 4 + c] as number) - (pxs[(i - 1) * 4 + c] as number)) ** 2;
          gy += ((pxs[(i + w) * 4 + c] as number) - (pxs[(i - w) * 4 + c] as number)) ** 2;
        }
        if (Math.sqrt(gx + gy) / 2 > p.tolerance * p.drift) continue;
        const l = 0.2126 * (pxs[i * 4] as number) + 0.7152 * (pxs[i * 4 + 1] as number) + 0.0722 * (pxs[i * 4 + 2] as number);
        const tint = Math.hypot(
          (pxs[i * 4] as number) - l - ((ground[0] as number) - gl),
          (pxs[i * 4 + 1] as number) - l - ((ground[1] as number) - gl),
          (pxs[i * 4 + 2] as number) - l - ((ground[2] as number) - gl),
        );
        if (tint <= p.tolerance * 0.45 && (dist[i] as number) <= p.tolerance * 8) driftOk[i] = 1;
      }
    }
  }
  const removed = new Uint8Array(n);
  const queue = new Int32Array(n);
  let head = 0;
  let tail = 0;
  const passable = (i: number) => near(i) || driftOk[i] === 1;
  const seedAt = (i: number) => {
    if (passable(i) && !removed[i]) {
      removed[i] = 1;
      queue[tail++] = i;
    }
  };
  for (let x = 0; x < w; x += 1) {
    seedAt(x);
    seedAt((h - 1) * w + x);
  }
  for (let y = 0; y < h; y += 1) {
    seedAt(y * w);
    seedAt(y * w + w - 1);
  }
  while (head < tail) {
    const i = queue[head++] as number;
    const x = i % w;
    const nbrs = [x > 0 ? i - 1 : -1, x < w - 1 ? i + 1 : -1, i >= w ? i - w : -1, i < n - w ? i + w : -1];
    for (const q of nbrs) {
      if (q >= 0 && !removed[q] && passable(q)) {
        removed[q] = 1;
        queue[tail++] = q;
      }
    }
  }
  let mask: Float32Array = new Float32Array(n);
  for (let i = 0; i < n; i += 1) mask[i] = removed[i] ? 0 : 1;
  if (p.holes) {
    // Ground pockets enclosed by the subject: components of ground-like pixels (as the flood fill reads them) it never reached.
    const label = new Uint8Array(n);
    const minArea = Math.max(40, n * 0.0008);
    for (let s = 0; s < n; s += 1) {
      if (!mask[s] || label[s] || !passable(s)) continue;
      const comp: number[] = [s];
      label[s] = 1;
      for (let k = 0; k < comp.length; k += 1) {
        const i = comp[k] as number;
        const x = i % w;
        for (const q of [x > 0 ? i - 1 : -1, x < w - 1 ? i + 1 : -1, i >= w ? i - w : -1, i < n - w ? i + w : -1]) {
          if (q >= 0 && mask[q] && !label[q] && passable(q)) {
            label[q] = 1;
            comp.push(q);
          }
        }
      }
      if (comp.length >= minArea) for (const i of comp) mask[i] = 0;
    }
  }
  if (p.cleanup > 0) {
    mask = morph(morph(mask, w, h, p.cleanup), w, h, -p.cleanup * 2);
    mask = morph(mask, w, h, p.cleanup);
    mask = Float32Array.from(mask, (v) => (v >= 0.5 ? 1 : 0));
  }
  if (p.keepLargest) mask = largestRegion(mask, w, h);
  if (p.choke > 0) mask = morph(mask, w, h, -p.choke);
  const alpha = p.feather > 0 ? blurPlane(mask, w, h, p.feather) : mask;
  // Layers, bottom to top: shadow, keyline, subject; "over"-composited into one straight-alpha picture.
  const keyMask = p.keyline > 0 ? morph(alpha, w, h, p.keyline) : null;
  const caster = keyMask ?? alpha;
  const shadow =
    p.shadow.opacity > 0 ? shiftPlane(blurPlane(caster, w, h, Math.max(0.5, p.shadow.blur)), w, h, p.shadow.dx, p.shadow.dy) : null;
  const out = newImg(w, h);
  for (let i = 0; i < n; i += 1) {
    let a = 0;
    let c0 = 0;
    let c1 = 0;
    let c2 = 0;
    const over = (r: number, g: number, b: number, la: number) => {
      if (la <= 0) return;
      const na = la + a * (1 - la);
      c0 = (r * la + c0 * a * (1 - la)) / na;
      c1 = (g * la + c1 * a * (1 - la)) / na;
      c2 = (b * la + c2 * a * (1 - la)) / na;
      a = na;
    };
    if (shadow) over(p.shadow.color[0], p.shadow.color[1], p.shadow.color[2], clampTo(shadow[i] as number, 0, 1) * p.shadow.opacity);
    if (keyMask) over(p.keylineColor[0], p.keylineColor[1], p.keylineColor[2], clampTo(keyMask[i] as number, 0, 1));
    over(img.px[i * 4] as number, img.px[i * 4 + 1] as number, img.px[i * 4 + 2] as number, clampTo(alpha[i] as number, 0, 1) * ((img.px[i * 4 + 3] as number) / 255));
    out.px[i * 4] = c0;
    out.px[i * 4 + 1] = c1;
    out.px[i * 4 + 2] = c2;
    out.px[i * 4 + 3] = a * 255;
  }
  return out;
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

/* ------------------------------------ ink to alpha, seamless tiles ------------------------------------ */

/**
 * Luma to alpha: paper (at or above `high`) becomes clear, ink (at or below `low`) solid, a smoothstep between so
 * hairlines stay crisp. The colour is set to `fill`, so the page prints the engraving in its own ink through a mask or
 * as it is. Any alpha the picture already has is kept (multiplied).
 */
export function inkAlpha(img: Img, low: number, high: number, fill: RGB, invert = false): Img {
  const out = cloneImg(img);
  const luma = lumaPlane(img);
  for (let i = 0; i < luma.length; i += 1) {
    const t = smooth(low, high, luma[i] as number);
    const a = invert ? t : 1 - t;
    out.px[i * 4] = fill[0];
    out.px[i * 4 + 1] = fill[1];
    out.px[i * 4 + 2] = fill[2];
    out.px[i * 4 + 3] = (img.px[i * 4 + 3] as number) * a;
  }
  return out;
}

/**
 * Make a crop repeat with no visible edge and no mirroring. The picture is offset by half its width and height: the
 * tile now joins its own opposite edges (they were neighbours in the source), and the old edges, which did not belong
 * together, sit on a cross through the middle. That cross is covered by cross-faded donors cut from the source itself:
 * the vertical seam by a copy that is only shifted vertically (continuous across that seam and across the wrap), the
 * horizontal seam by a copy only shifted horizontally, and the crossing by the unshifted source.
 */
export function seamless(img: Img, feather: number): Img {
  const { w, h } = img;
  const hw = Math.floor(w / 2);
  const hh = Math.floor(h / 2);
  const fx = Math.max(1, Math.round(w * feather));
  const fy = Math.max(1, Math.round(h * feather));
  const out = newImg(w, h);
  for (let y = 0; y < h; y += 1) {
    const wy = 1 - smooth(0, fy, Math.abs(y - hh));
    for (let x = 0; x < w; x += 1) {
      const wx = 1 - smooth(0, fx, Math.abs(x - hw));
      const o = (y * w + x) * 4;
      const sh = (((y + hh) % h) * w + ((x + hw) % w)) * 4; // shifted both ways
      const dv = (((y + hh) % h) * w + x) * 4; // shifted down only: joins across the vertical seam
      const dh = (y * w + ((x + hw) % w)) * 4; // shifted across only: joins across the horizontal seam
      for (let c = 0; c < 4; c += 1) {
        let v = lerp(img.px[sh + c] as number, img.px[dv + c] as number, wx);
        v = lerp(v, img.px[dh + c] as number, wy);
        v = lerp(v, img.px[o + c] as number, wx * wy);
        out.px[o + c] = v;
      }
    }
  }
  return out;
}
