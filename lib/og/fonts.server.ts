/**
 * The faces every rendered image uses: Geist and Geist Mono, the same two
 * families as the site and app tier (redesign E8).
 *
 * `@fontsource-variable` ships WOFF2 variable files. `scripts/gen-og-fonts.py` pins static instances of the installed
 * package's latin subset into `public/fonts/og/`, and they are read from disk here,
 * so rendering a card never touches the network (it used to fetch Inter from
 * fonts.gstatic.com and had a cooldown for when that failed).
 */

import { readFileSync } from 'node:fs';
import path from 'node:path';

export const OG_FONT_SANS = 'Geist';
export const OG_FONT_MONO = 'Geist Mono';
/** RMH Med Schools keeps its own face on its cards (`./med-card.server`), as its pages do (L8). */
export const OG_FONT_DM_SANS = 'DM Sans';

/** RMH Deeplink keeps its own display face on its cards (`./deeplink-card.server`), as its pages do (L8). */
export const OG_FONT_IM_FELL = 'IM Fell English';

/** Adaptive Intelligence keeps its own face on its cards (`./ai-card.server`), as its pages do (L8). */
export const OG_FONT_INTER = 'Inter';

/** The site's own faces, on every card in the shared frame (`./chrome.server`): the default pair of `lib/appearance/fonts.ts`. */
export const OG_FONT_SITE = 'PP Neue Montreal';
export const OG_FONT_SITE_MONO = 'DM Mono';

type Weight = 400 | 500 | 600 | 700 | 800;
const SANS_FILES: Record<Weight, string> = {
  400: 'Geist-400.ttf',
  500: 'Geist-500.ttf',
  600: 'Geist-600.ttf',
  700: 'Geist-700.ttf',
  800: 'Geist-800.ttf',
};
const MONO_FILES: Partial<Record<Weight, string>> = {
  400: 'GeistMono-400.ttf',
  700: 'GeistMono-700.ttf',
};
const DM_SANS_FILES = {
  400: 'DMSans-400.ttf',
  500: 'DMSans-500.ttf',
  600: 'DMSans-600.ttf',
} as const;

// Dev and tests run from the app root; the production image runs from /app with the
// built public tree under .output/public (same lookup as lib/rmhvibe/vibe-bundle).
const ROOTS = [
  path.join(process.cwd(), 'public', 'fonts', 'og'),
  path.join(process.cwd(), '.output', 'public', 'fonts', 'og'),
  path.join(process.cwd(), 'dist', 'public', 'fonts', 'og'),
];

const cache = new Map<string, Buffer>();

function readFont(file: string): Buffer {
  const hit = cache.get(file);
  if (hit) return hit;
  let lastErr: unknown;
  for (const root of ROOTS) {
    try {
      const buf = readFileSync(path.join(root, file));
      cache.set(file, buf);
      return buf;
    } catch (err) {
      lastErr = err;
    }
  }
  throw new Error(`OG font ${file} not found (${String(lastErr)})`);
}

export interface CardFont {
  name: string;
  data: Buffer;
  weight: Weight;
  style: 'normal';
}

/** Geist at the given weights, and Geist Mono (400/700) when `mono` is set. */
export function cardFontFaces(opts: { weights: readonly Weight[]; mono?: boolean }): CardFont[] {
  const faces: CardFont[] = opts.weights.map((weight) => ({
    name: OG_FONT_SANS,
    data: readFont(SANS_FILES[weight]),
    weight,
    style: 'normal' as const,
  }));
  if (opts.mono) {
    for (const [w, file] of Object.entries(MONO_FILES)) {
      faces.push({
        name: OG_FONT_MONO,
        data: readFont(file as string),
        weight: Number(w) as Weight,
        style: 'normal' as const,
      });
    }
  }
  return faces;
}

/**
 * The site's main face with its Cyrillic, and DM Mono: the same files the site serves. The site draws 500 and 600 from the
 * one medium cut (`app/fonts/choice/neue-montreal.css`), and so does a card.
 */
export function siteFontFaces(): CardFont[] {
  const face = (name: string, file: string, weight: Weight): CardFont => ({
    name,
    data: readFont(`${file}-${weight === 400 ? 400 : 500}.woff2`),
    weight,
    style: 'normal',
  });
  return [
    ...([400, 500, 600] as const).flatMap((weight) => [
      face(OG_FONT_SITE, 'NeueMontreal', weight),
      face(`${OG_FONT_SITE} Cyrillic`, 'NeueMontrealCyrillic', weight),
    ]),
    ...([400, 500] as const).map((weight) => face(OG_FONT_SITE_MONO, 'DMMono', weight)),
  ];
}

/** DM Sans 400/500/600 (static instances, `scripts/gen-og-fonts.py`): the RMH Med Schools cards. */
export function dmSansFontFaces(): CardFont[] {
  return ([400, 500, 600] as const).map((weight) => ({
    name: OG_FONT_DM_SANS,
    data: readFont(DM_SANS_FILES[weight]),
    weight,
    style: 'normal' as const,
  }));
}

/** IM Fell English 400, roman and italic: the RMH Deeplink cards. */
export function imFellFontFaces(): { name: string; data: Buffer; weight: 400; style: 'normal' | 'italic' }[] {
  return [
    { name: OG_FONT_IM_FELL, data: readFont('ImFellEnglish-400.ttf'), weight: 400, style: 'normal' },
    { name: OG_FONT_IM_FELL, data: readFont('ImFellEnglish-400-italic.ttf'), weight: 400, style: 'italic' },
  ];
}

/** Inter 400 and 600 (static instances of the vendored variable face): the Adaptive Intelligence cards. */
export function interFontFaces(): CardFont[] {
  return ([400, 600] as const).map((weight) => ({
    name: OG_FONT_INTER,
    data: readFont(`Inter-${weight}.ttf`),
    weight,
    style: 'normal' as const,
  }));
}

/** Literata 400 and 600: the RMH Research cards, set in the microsite's own face. */
export const OG_FONT_LITERATA = 'Literata';

export function researchFontFaces(): CardFont[] {
  return [
    { name: OG_FONT_LITERATA, data: readFont('Literata-400.ttf'), weight: 400, style: 'normal' },
    { name: OG_FONT_LITERATA, data: readFont('Literata-600.ttf'), weight: 600, style: 'normal' },
  ];
}

/** RMH Deadlock keeps its wordmark and figure faces on its cards (`./deadlock-card.server`), as its pages do (L8). */
export const OG_FONT_VALVE_PULP = 'VALVE Pulp';
export const OG_FONT_VALVE_ORACLE = 'VALVE Oracle';

/**
 * The game's own two faces (app/fonts/deadlock.css): VALVE Oracle for the RMHLOCK wordmark and headings, and VALVE
 * Pulp's small caps for every figure. Each file is one weight; it is registered at the weights the card asks
 * for, so the renderer never reaches for another face.
 */
export function deadlockFontFaces(): CardFont[] {
  const pulp = readFont('ValvePulp-700.ttf');
  const oracle = readFont('ValveOracle-600.ttf');
  return [
    { name: OG_FONT_VALVE_ORACLE, data: oracle, weight: 800, style: 'normal' },
    { name: OG_FONT_VALVE_PULP, data: pulp, weight: 500, style: 'normal' },
    { name: OG_FONT_VALVE_PULP, data: pulp, weight: 800, style: 'normal' },
  ];
}
