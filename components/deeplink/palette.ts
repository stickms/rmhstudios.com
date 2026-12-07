/**
 * RMH Deeplink's canonical colours, the one table every page reads (client-safe, no imports). Pigments come in two
 * variants: `lapis` for text and marks on the lapis grounds, `vellum` for text and marks on vellum. The core tokens are
 * mirrored in `deeplink.css`; `__tests__/contrast.test.ts` checks every pair that carries text.
 */
export const CORE = {
  lapis0: '#050b24',
  lapis1: '#0b1640',
  lapis2: '#13235e',
  lapis3: '#1d3384',
  enamel: '#08101f',
  gilt: '#d9b65c',
  giltHi: '#f6e3a1',
  giltLo: '#8f6d27',
  giltInk: '#7a5a1c',
  vellum: '#f1e6c8',
  vellumHi: '#f3ebd5',
  vellumTooth: '#ebdfc0',
  buff: '#e5d5aa',
  ink: '#2b1e10',
  inkSoft: '#5b4731',
  text: '#efe4c6',
  textSoft: '#c9bf9f',
  carmine: '#b3263a',
  carmineInk: '#a3202f',
  carmineHi: '#e0566a',
  /** The darkest texel of the gold-leaf picture: what foil text is measured at. */
  foilDarkest: '#b8913e',
  /** The darkest texel of the brass faceplate picture (a measured patch of the Zaman astrolabe). */
  brassDarkest: '#c09c48',
  oxblood: '#641c26',
} as const;

export type PigmentId = 'vermilion' | 'orpiment' | 'leadTinYellow' | 'verdigris' | 'malachite' | 'azurite' | 'murex' | 'roseMadder' | 'oxblood';

export interface Pigment {
  lapis: string;
  vellum: string;
}

export const PIGMENTS: Readonly<Record<PigmentId, Pigment>> = {
  vermilion: { lapis: '#ff9d7a', vellum: '#b5370a' },
  orpiment: { lapis: '#ffb35c', vellum: '#8a4a00' },
  leadTinYellow: { lapis: '#f2e27a', vellum: '#6b5a00' },
  verdigris: { lapis: '#6fd3c8', vellum: '#1e6b66' },
  malachite: { lapis: '#8fdc8a', vellum: '#2a6436' },
  azurite: { lapis: '#9cc0ff', vellum: '#2d4fa8' },
  murex: { lapis: '#d0a8ff', vellum: '#6b3fa0' },
  roseMadder: { lapis: '#ff9fc0', vellum: '#9b2d4a' },
  oxblood: { lapis: '#ff9a9a', vellum: '#641c26' },
};

/** Figure series per ground (1.4): s1 solid, s2 dashed, s3 dotted, ref a long dash, always labelled. */
export const SERIES = {
  vellum: { s1: PIGMENTS.azurite.vellum, s2: CORE.carmine, s3: PIGMENTS.orpiment.vellum, ref: CORE.inkSoft },
  buff: { s1: CORE.ink, s2: PIGMENTS.malachite.vellum, s3: CORE.carmineInk, ref: CORE.inkSoft },
  lapis: { s1: CORE.gilt, s2: PIGMENTS.azurite.lapis, s3: CORE.carmineHi, ref: CORE.textSoft },
  enamel: { s1: PIGMENTS.verdigris.lapis, s2: CORE.giltHi, s3: PIGMENTS.murex.lapis, ref: CORE.textSoft },
} as const;

/** Roman numerals for plates and articles; Arabic readers get their own digits (`plateNumeral`). */
const ROMAN: readonly [number, string][] = [
  [10, 'X'],
  [9, 'IX'],
  [5, 'V'],
  [4, 'IV'],
  [1, 'I'],
];

export function plateNumeral(n: number, lang = 'en'): string {
  if (lang.startsWith('ar')) return new Intl.NumberFormat('ar-EG-u-nu-arab', { useGrouping: false }).format(n);
  let rest = n;
  let out = '';
  for (const [v, s] of ROMAN) {
    while (rest >= v) {
      out += s;
      rest -= v;
    }
  }
  return out;
}
