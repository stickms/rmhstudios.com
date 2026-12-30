/**
 * The colours of a page, this one or one that is not here yet, as the browser works them out for the reader's theme
 * (web-rs/crates/ui/sheets/ground.css, components/shell/globe-nav.css). They are asked of one hidden element, whose
 * `data-set` says which page.
 */
import { COLOURS, INKS } from './globe/pose';
import { MOST, WILD, toneOf } from './globe/tree';
import type { Set } from './space/sets';

const root = document.documentElement;
const GROUND = {
  ground: 'var(--ground,var(--site-bg))',
  set: 'var(--set,color-mix(in oklab,var(--site-accent) 38%,var(--site-bg)))',
  lit: 'var(--ground-lit,color-mix(in oklab,var(--site-surface) 80%,var(--site-accent)))',
};
const NAMES = [...Object.keys(GROUND), ...INKS];
/** Any property that is a colour will do to have one worked out. */
const ASK = ['color', 'border-top-color', 'border-right-color', 'border-bottom-color', 'border-left-color'].concat([
  'outline-color',
  'caret-color',
  'text-decoration-color',
  'column-rule-color',
]);
// Written on the element, above every sheet: an extension that recolours the page would recolour the drawing with it, and
// only in part.
const LOOK = `display:none!important;${ASK.map(
  (name, i) => `${name}:${Object.values(GROUND)[i] ?? `color(from var(--p-${NAMES[i]}) srgb r g b)`}!important`,
).join(';')}`;

let probe: HTMLElement | undefined;
function read(set: string | undefined, from: number, to: number): string[] {
  if (!probe) {
    probe = document.createElement('i');
    probe.className = 'space-ink';
    probe.style.cssText = LOOK;
    // Beside the body, whose tones are the page's own.
    root.append(probe);
  }
  if (set) probe.dataset.set = set;
  else delete probe.dataset.set;
  const style = getComputedStyle(probe);
  return ASK.slice(from, to).map((name) => style.getPropertyValue(name));
}

export type Inks = { ground: string; set: string; lit: string };
/** What the space behind a page is drawn in. */
export function inksOf(set?: string): Inks {
  const [ground, tone, lit] = read(set, 0, 3) as [string, string, string];
  return { ground, set: tone, lit };
}

type Ink = readonly number[];
const mix = (a: Ink, b: Ink, share: number): number[] => a.map((v, i) => v * share + b[i]! * (1 - share));
/** The light's six and its four tones. The stylesheet has the same mixes for the still picture (`--p-g1` to `--p-g4`). */
const kept = new Map<string, { six: number[][]; tones: number[][] }>();
export const forgetInks = (): void => kept.clear();
function light(set?: Set): { six: number[][]; tones: number[][] } {
  const known = kept.get(set ?? '');
  if (known) return known;
  // `color(srgb .1 .2 .3)`, which can be past what a screen shows.
  const six = read(set, 3, 9).map((ink) =>
    (ink.match(/-?[\d.]+(e-?\d+)?/g) ?? []).slice(0, 3).map((v) => Math.max(0, Math.min(1, Number(v)))),
  );
  const [, , lit, hot, a, b] = six as [Ink, Ink, number[], Ink, Ink, Ink];
  const inks = { six, tones: [lit, mix(lit, a, 0.45), mix(lit, b, 0.4), mix(lit, hot, 0.5)] };
  kept.set(set ?? '', inks);
  return inks;
}

/** Everything the light is drawn in on a page of `set`, for `many` places. The one at `own` has the colour of its own page. */
export function lightInks(
  set: Set | undefined,
  many: number,
  own?: { at: number; set: Set | undefined },
): Float32Array {
  const { six, tones } = light(set);
  const out = [...six.flat()];
  for (let i = 0; i < MOST; i++)
    out.push(...(own?.at === i ? light(own.set).six[2]! : tones[toneOf(i, Math.max(many, 1))]!));
  for (let i = 0; i < WILD; i++) out.push(...tones[i % 2 ? 0 : 1]!);
  // The one that reaches for the hand.
  out.push(...six[2]!);
  return new Float32Array(out.slice(0, COLOURS));
}
