/**
 * The ink's colours, read from the site's tokens so the field follows them: `--rc-emerald`, `--rc-teal` and
 * `--rc-cobalt` on `.rmhc-root` (paper) and inside `.rc-tone-deep` (where they are re-mapped to mint, light teal and
 * sky). Also the contrast maths the palette is tuned against. No three import.
 */

/** sRGB, 0..255 per channel. */
export type Rgb = readonly [number, number, number];
/** The three colours of one tone, in shader order c1, c2, c3. */
export type Trio = readonly [Rgb, Rgb, Rgb];

export interface InkPalette {
  paper: Trio;
  deep: Trio;
  /** The grounds the ink is composited onto: paper, the tint panel and deep. */
  grounds: { paper: Rgb; tint: Rgb; deep: Rgb };
}

/** The tokens as core.css sets them today: the fallback when the stylesheet cannot be read (tests, a failed read). */
export const DEFAULT_PALETTE: InkPalette = {
  // c1 cobalt, c2 emerald across the ribbon (the camera sees mostly the c2 half, so emerald leads); c3 teal where the
  // ribbon rises toward the camera.
  paper: [
    [27, 63, 214],
    [10, 107, 74],
    [10, 100, 128],
  ],
  deep: [
    [143, 176, 255],
    [111, 227, 181],
    [128, 202, 218],
  ],
  grounds: { paper: [238, 240, 235], tint: [228, 231, 224], deep: [10, 31, 26] },
};

const clamp255 = (n: number) => Math.max(0, Math.min(255, Math.round(n)));

/**
 * A computed colour as `[r, g, b]` (0..255), or null. Takes what getComputedStyle returns for a custom property (the
 * declared text, so `#0a6b4a`, `#0a6`, ` #6fe3b5`) or for a colour property (`rgb(10, 107, 74)`, `rgb(10 107 74 / 1)`,
 * `color(srgb 0.04 0.42 0.29)`).
 */
export function parseColor(input: string | null | undefined): Rgb | null {
  if (!input) return null;
  const s = input.trim().toLowerCase();
  if (s.startsWith('#')) {
    const h = s.slice(1);
    if (!/^[0-9a-f]+$/.test(h)) return null;
    if (h.length === 3 || h.length === 4) {
      return [parseInt(h[0] + h[0], 16), parseInt(h[1] + h[1], 16), parseInt(h[2] + h[2], 16)];
    }
    if (h.length === 6 || h.length === 8) {
      return [parseInt(h.slice(0, 2), 16), parseInt(h.slice(2, 4), 16), parseInt(h.slice(4, 6), 16)];
    }
    return null;
  }
  const fn = /^(rgba?|color)\(([^)]*)\)$/.exec(s);
  if (!fn) return null;
  const parts = fn[2]
    .replace(/\//g, ' ')
    .split(/[\s,]+/)
    .filter(Boolean);
  if (fn[1] === 'color') {
    if (parts[0] !== 'srgb' || parts.length < 4) return null;
    const v = parts.slice(1, 4).map((p) => (p.endsWith('%') ? parseFloat(p) / 100 : parseFloat(p)));
    if (v.some((n) => !Number.isFinite(n))) return null;
    return [clamp255(v[0] * 255), clamp255(v[1] * 255), clamp255(v[2] * 255)];
  }
  if (parts.length < 3) return null;
  const v = parts.slice(0, 3).map((p) => (p.endsWith('%') ? (parseFloat(p) / 100) * 255 : parseFloat(p)));
  if (v.some((n) => !Number.isFinite(n))) return null;
  return [clamp255(v[0]), clamp255(v[1]), clamp255(v[2])];
}

/** Reads the palette from the live stylesheet: the tokens on `root` and inside a deep-tone probe. */
export function readPalette(root: Element | null): InkPalette {
  if (!root || typeof getComputedStyle !== 'function') return DEFAULT_PALETTE;
  const probe = root.ownerDocument.createElement('div');
  probe.className = 'rc-tone-deep';
  probe.hidden = true;
  root.appendChild(probe);
  try {
    const p = getComputedStyle(root);
    const d = getComputedStyle(probe);
    const get = (cs: CSSStyleDeclaration, name: string, fallback: Rgb) =>
      parseColor(cs.getPropertyValue(name)) ?? fallback;
    const P = DEFAULT_PALETTE;
    return {
      paper: [get(p, '--rc-cobalt', P.paper[0]), get(p, '--rc-emerald', P.paper[1]), get(p, '--rc-teal', P.paper[2])],
      deep: [get(d, '--rc-cobalt', P.deep[0]), get(d, '--rc-emerald', P.deep[1]), get(d, '--rc-teal', P.deep[2])],
      grounds: {
        paper: get(p, '--rc-paper', P.grounds.paper),
        tint: get(p, '--rc-paper-2', P.grounds.tint),
        deep: get(p, '--rc-deep', P.grounds.deep),
      },
    };
  } finally {
    probe.remove();
  }
}

/** `[r, g, b]` as 0..1 floats for a vec3 uniform: raw sRGB, as upstream passes it (no colour-space conversion). */
export function toUnit(c: Rgb): [number, number, number] {
  return [c[0] / 255, c[1] / 255, c[2] / 255];
}

const lin = (c: number) => {
  const s = c / 255;
  return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
};
/** WCAG relative luminance. */
export function luminance(c: Rgb): number {
  return 0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2]);
}
/** WCAG contrast ratio. */
export function contrast(a: Rgb, b: Rgb): number {
  const la = luminance(a);
  const lb = luminance(b);
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
}

/**
 * What a field colour `c` becomes once composited onto `ground`: on a light ground the heading group multiplies
 * (`c * ground`), on deep it screens (`1 - (1 - c)(1 - ground)`). The same maths as the CSS in styles/ink.css.
 */
export function composite(c: Rgb, ground: Rgb, mode: 'multiply' | 'screen'): Rgb {
  if (mode === 'multiply') return [(c[0] * ground[0]) / 255, (c[1] * ground[1]) / 255, (c[2] * ground[2]) / 255];
  return [
    255 - ((255 - c[0]) * (255 - ground[0])) / 255,
    255 - ((255 - c[1]) * (255 - ground[1])) / 255,
    255 - ((255 - c[2]) * (255 - ground[2])) / 255,
  ];
}

/**
 * The fragment shader's colour for a mix position: `x` is smoothstep(-3, 3, vPos.x) and `z` is clamp(vPos.z * uZ, 0,
 * 1), both 0..1, then times `light` (and lifted toward white by `glow`).
 */
export function fieldColor(trio: Trio, x: number, z: number, light: number, glow = 0): Rgb {
  const mix = (a: number, b: number, t: number) => a + (b - a) * t;
  const out = [0, 1, 2].map((i) => {
    const c = mix(mix(trio[0][i], trio[1][i], x), trio[2][i], z) * light;
    return Math.min(255, mix(c, 255, glow));
  });
  return [out[0], out[1], out[2]];
}

/**
 * The lowest contrast any frame can reach on `ground`: the shader clamps both mix positions to 0..1, so every pixel is
 * one of these mixes. Sampled on a 41 x 41 grid of (x, z), with the 8-bit rounding the canvas applies.
 */
export function worstContrast(
  trio: Trio,
  ground: Rgb,
  mode: 'multiply' | 'screen',
  light: number,
  glow = 0,
): { min: number; at: [number, number] } {
  let min = Infinity;
  let at: [number, number] = [0, 0];
  for (let i = 0; i <= 40; i++) {
    for (let j = 0; j <= 40; j++) {
      const raw = fieldColor(trio, i / 40, j / 40, light, glow);
      const c = composite([Math.round(raw[0]), Math.round(raw[1]), Math.round(raw[2])], ground, mode);
      const r = contrast(c, ground);
      if (r < min) {
        min = r;
        at = [i / 40, j / 40];
      }
    }
  }
  return { min, at };
}

/* ── the pointer's reaction ─────────────────────────────────────────────────────────────────────────────────────── */

/**
 * Where the colour mix gathers near the pointer: both mix positions move toward this point of the palette (x along
 * c1 to c2, z toward c3), here c1, the one colour the drifting field is not mostly made of, so the shift is seen. A mix of two palette colours stays in the palette, so on paper the reaction is a shift
 * inside it and never a lift toward white. `lift` is the deep ground's own: it brightens toward white by this much at
 * the pointer (more contrast there, never less).
 */
export const PULL = { x: 0, z: 0, lift: 0.18 } as const;

const smooth01 = (t: number) => {
  const u = Math.max(0, Math.min(1, t));
  return u * u * (3 - 2 * u);
};

/** The pointer's weight at `dist` radii from it: 1 at the pointer, 0 from one radius out, smooth between. */
export function falloff(dist: number): number {
  return 1 - smooth01(dist);
}

/** The shader's mix positions after the pull `k` (falloff times eased strength, 0..1). */
export function pulledMix(x: number, z: number, k: number): [number, number] {
  const w = Math.max(0, Math.min(1, k));
  return [x + (PULL.x - x) * w, z + (PULL.z - z) * w];
}

/** The shader's colour for a mix position under the pull `k`; `deep` adds the lift toward white. */
export function reactedColor(trio: Trio, x: number, z: number, light: number, k: number, deep: boolean): Rgb {
  const [px, pz] = pulledMix(x, z, k);
  return fieldColor(trio, px, pz, light, deep ? PULL.lift * Math.max(0, Math.min(1, k)) : 0);
}

/** The lowest contrast over every mix position and every pull strength (0, 0.1 ... 1), as the canvas rounds. */
export function worstReactedContrast(
  trio: Trio,
  ground: Rgb,
  mode: 'multiply' | 'screen',
  light: number,
): { min: number; at: [number, number, number] } {
  let min = Infinity;
  let at: [number, number, number] = [0, 0, 0];
  for (let m = 0; m <= 10; m++) {
    for (let i = 0; i <= 20; i++) {
      for (let j = 0; j <= 20; j++) {
        const raw = reactedColor(trio, i / 20, j / 20, light, m / 10, mode === 'screen');
        const c = composite([Math.round(raw[0]), Math.round(raw[1]), Math.round(raw[2])], ground, mode);
        const r = contrast(c, ground);
        if (r < min) {
          min = r;
          at = [i / 20, j / 20, m / 10];
        }
      }
    }
  }
  return { min, at };
}
