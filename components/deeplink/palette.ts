/**
 * RMH Deeplink's canonical colours, the one table every page reads (client-safe, no imports). The clinic scheme: cool
 * white, graphite and one teal accent. The names are the ones the page sheets use (they began as lapis, gilt and
 * vellum); `deeplink.css` binds each to the clinic role beside it here, and `__tests__/contrast.test.ts` checks that
 * the two agree and that every pair that carries text reaches 4.5:1.
 */
export const CORE = {
  /** The page ground, `--dlc-bg` and `--dl-lapis-1`. */
  ground: '#eef1f3',
  /** Input fields, `--dl-lapis-0`. */
  field: '#e6eaed',
  /** Bands and panels, `--dl-lapis-2`. */
  panel: '#e2e7ea',
  /** The deepest hover on the ground, `--dl-lapis-3`. */
  hover: '#d3dae0',
  /** A leaf: a card, a plate, the title band (`--dl-vellum`). */
  leaf: '#ffffff',
  /** The ink on the ground and on a leaf (`--dl-text`, `--dl-ink`, `--dl-gilt-hi`). */
  ink: '#0c1116',
  /** The soft ink (`--dl-text-soft`, `--dl-ink-soft`). */
  soft: '#46505a',
  /** The one accent, for text, rules and fills (`--dl-gilt`, `--dlc-acc-ink`). */
  accent: '#005f57',
  /** The accent as the walk draws it: marks and dots, never text (`--dlc-acc`). */
  accentMark: '#00776d',
  /** Danger and refusal, always with a word and a glyph (`--dl-carmine`). */
  carmine: '#a3202f',
  oxblood: '#641c26',
  /** The graphite of a dark readout (`--dl-enamel`) and the ink, soft ink and accent re-bound inside it. */
  graphite: '#121920',
  graphiteInk: '#eef1f3',
  graphiteSoft: '#b9c4cc',
  graphiteAccent: '#7fd8cc',
} as const;

/** Figure series per ground (`figures.css`, `instrument.css`): s1 solid, s2 dashed, s3 dotted, always labelled. */
export const SERIES = {
  leaf: { ground: CORE.leaf, s1: '#2d4fa8', s2: CORE.carmine, s3: '#8a4a00', ref: CORE.soft },
  buff: { ground: '#f7f9fa', s1: CORE.ink, s2: '#2a6436', s3: CORE.carmine, ref: CORE.soft },
  panel: { ground: CORE.panel, s1: '#1e6b66', s2: CORE.ink, s3: '#6b3fa0', ref: CORE.soft },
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
