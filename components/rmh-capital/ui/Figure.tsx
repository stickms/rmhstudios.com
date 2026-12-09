/**
 * An amount or a count, printed as text (never drawn by a counter), with tabular lining figures. Every figure is set
 * at one width (the figure width token, 112.5%), whatever it counts: "$50" and "$955 billion" are the same face. Pass
 * the real quantity as `amount` (dollars) only to draw its `scale`. `shift` sets it in the live shader ink through
 * `<Ink>` (large sizes only). `transitionName` lets it travel between pages (`rc-deal-<id>`; once per page).
 * `scale` draws a `<ScaleNote>` of `amount` (dollars) under the number, as wide as the figure.
 *
 * It always fits its box: the figure carries its own width in em (`figureEm`, from the text), and
 * styles/ui.css caps the size so that width fits the room it has (`--rc-fig-room`: the screen less the panel's
 * padding, a column's measure inside `<Column>`, the slip's inside `<Ticket>`). At desktop sizes the cap only bites
 * on a figure that would have run out of its box. A figure that is a word ("Strategic advisor") wraps.
 */
import { useEffect, useLayoutEffect, useRef } from 'react';
import type { CSSProperties } from 'react';
import { Ink } from '../ink/Ink';
import { ScaleNote } from './ScaleNote';

export type FigureSize = 'giant' | 'large' | 'medium' | 'small';

export interface FigureProps {
  value: string;
  unit?: string;
  label?: string;
  amount?: number;
  size?: FigureSize;
  shift?: boolean;
  transitionName?: string;
  /** Draw the Deals axis in miniature under the number, with `amount` (US dollars) on it. */
  scale?: boolean;
  /** An id on the figure, for a link that names its description by it. */
  id?: string;
  /**
   * Roll the number in: each character is its own span (`--c` is its place) that rises into position when an ancestor
   * `[data-rc-watch]` is seen (styles/ui.css). Never a counter: only the real value is ever on screen. The number
   * is named once for assistive tech and its characters are hidden from it.
   */
  roll?: boolean;
  className?: string;
}

/** Advance widths of the figure face, before the width and tracking, in em, measured from Mona Sans at 560. */
function glyphEm(c: string): number {
  if (/[0-9$+–−#]/.test(c)) return 0.69;
  if (c === '%') return 0.95;
  if (/[.,:;'’]/.test(c)) return 0.18;
  if (/\s/.test(c)) return 0.19;
  if (/[iljtfr!|]/.test(c)) return 0.32;
  if (/[a-z]/.test(c)) return 0.57;
  if (/[A-Z]/.test(c)) return 0.74;
  return 0.7;
}

/** The figure width's share of the advances below. Measured in Chrome at 112.5% with its tracking (the widest of eleven
 *  samples was 0.98 of the estimate), so the estimate never falls short; `figureEm` adds 4% on top. */
const FIGURE_STRETCH = 0.95;

const runEm = (s: string) => [...s].reduce((sum, c) => sum + glyphEm(c), 0);
const longestWordEm = (s: string) => Math.max(0, ...s.split(/\s+/).map(runEm));

/**
 * How wide a figure's number is, in em of its font size: the value, a space and the unit (set at 0.42em), at the one figure
 * width (112.5%), with a little to spare. A figure that is a word wraps, so only
 * its longest word counts.
 */
export function figureEm(value: string, unit: string | undefined): number {
  const stretch = FIGURE_STRETCH;
  const text = !/\d/.test(value);
  let w: number;
  if (text) w = Math.max(longestWordEm(value), unit ? longestWordEm(unit) * 0.42 : 0);
  else w = runEm(value) + (unit ? glyphEm(' ') + runEm(unit) * 0.42 : 0);
  return Math.round(w * stretch * 1.04 * 100) / 100;
}

const useIsoLayoutEffect = typeof window === 'undefined' ? useEffect : useLayoutEffect;

/**
 * A rolled figure sets each character in its own box, which drops the font's kerning between neighbours. This puts
 * it back: the whole value is set once in a hidden probe, and each character box gets the difference between its
 * place in the probe and its own width as `--k` (em), a margin that is zero for a font with no kerning. So a `roll`
 * figure is exactly as wide as a plain one.
 */
/** Kerning between two neighbours in em, by the face that set them. Em values do not depend on the size. */
const KERN = new Map<string, number>();
/** Font events and the first `fonts.ready` already answered: sixteen figures hear each one, the cache is dropped once. */
const HEARD = new WeakSet<object>();
const READY = {};
const faceOf = (el: Element) => {
  const cs = getComputedStyle(el);
  return `${cs.fontFamily}|${cs.fontWeight}|${cs.fontStretch}|${cs.fontVariationSettings}`;
};
/** Forget what was measured (a face has just loaded, so the widths are the real font's now). Once per `token`. */
function forgetKerning(token: object) {
  if (HEARD.has(token)) return;
  HEARD.add(token);
  KERN.clear();
}

function restoreKerning(bdi: HTMLElement, value: string) {
  const spans = [...bdi.querySelectorAll<HTMLElement>('.rc-fig-c')];
  const host = bdi.parentElement;
  if (spans.length < 2 || !host) return;
  const face = faceOf(host);
  // The neighbours that touch (a space between two characters breaks the pair).
  const pairs: { span: HTMLElement; a: string; b: string }[] = [];
  const loose: HTMLElement[] = [];
  let j = 0;
  let prev: { c: string; span: HTMLElement } | null = null;
  let gap = false;
  for (const c of [...value]) {
    if (/\s/.test(c)) {
      gap = true;
      continue;
    }
    const span = spans[j++];
    if (!span) break;
    if (prev) {
      if (gap) loose.push(prev.span);
      else pairs.push({ span: prev.span, a: prev.c, b: c });
    }
    prev = { c, span };
    gap = false;
  }
  if (prev) loose.push(prev.span);

  // What the cache lacks is measured in ONE layout: every single character and every pair is a box of its own in a
  // hidden probe, written first, then read. Layout widths only (offsetWidth ignores transforms): a slip that is
  // mid-unfurl is rotated in 3D, and a bounding rectangle would measure its projection. The probe is set at 1000px
  // so whole pixels give 0.001em: the kerning is the pair's width less the two characters' own.
  const missing = pairs.filter((q) => !KERN.has(`${face}|${q.a}${q.b}`));
  if (missing.length > 0) {
    const texts = [...new Set(missing.flatMap((q) => [q.a, q.b, q.a + q.b]))];
    const probe = document.createElement('bdi');
    probe.setAttribute('aria-hidden', 'true');
    probe.dir = 'ltr';
    probe.style.cssText =
      'position:absolute;visibility:hidden;pointer-events:none;white-space:nowrap;display:block;font-size:1000px;';
    const boxes = texts.map((t) => {
      const box = document.createElement('span');
      box.style.cssText = 'display:inline-block;white-space:pre;';
      box.textContent = t;
      probe.append(box);
      return box;
    });
    host.append(probe);
    const w = new Map(texts.map((t, i) => [t, boxes[i]!.offsetWidth]));
    probe.remove();
    for (const q of missing) KERN.set(`${face}|${q.a}${q.b}`, (w.get(q.a + q.b)! - w.get(q.a)! - w.get(q.b)!) / 1000);
  }
  for (const q of pairs) q.span.style.setProperty('--k', String(KERN.get(`${face}|${q.a}${q.b}`) ?? 0));
  for (const span of loose) span.style.removeProperty('--k');
}

export function Figure({
  value,
  unit,
  label,
  amount,
  size = 'large',
  shift = false,
  transitionName,
  scale = false,
  id,
  roll = false,
  className = '',
}: FigureProps) {
  const style = {
    '--rc-fig-em': Math.max(1, figureEm(value, unit)),
  } as CSSProperties;
  const nStyle = transitionName ? ({ viewTransitionName: transitionName } as CSSProperties) : undefined;
  const text = !/\d/.test(value);
  // `<bdi>`: the number takes its direction from its own text, so "$35 million" or "20+" reads the same in a
  // right-to-left page (an Arabic figure is right to left by its own letters) while the box still aligns to the start.
  const unitEl = unit ? (
    <>
      {' '}
      <span className="rc-figure-unit" aria-hidden={roll ? true : undefined}>{unit}</span>
    </>
  ) : null;
  let place = 0;
  const bdiRef = useRef<HTMLElement | null>(null);
  useIsoLayoutEffect(() => {
    const el = bdiRef.current;
    if (!roll || !el) return;
    const run = () => restoreKerning(el, value);
    run();
    const fonts = typeof document !== 'undefined' ? document.fonts : undefined;
    void fonts?.ready.then(() => {
      forgetKerning(READY);
      run();
    });
    // Only a face this figure is set in changes its widths: another family finishing (the body's, an icon's) is
    // ignored, so no figure is measured again in the middle of the journey for a font it does not use.
    const onFonts = (e: Event) => {
      const faces = (e as Event & { fontfaces?: FontFace[] }).fontfaces ?? [];
      const family = getComputedStyle(el).fontFamily;
      if (faces.length > 0 && !faces.some((f) => family.includes(f.family.replace(/["']/g, '')))) return;
      forgetKerning(e);
      run();
    };
    fonts?.addEventListener?.('loadingdone', onFonts);
    return () => fonts?.removeEventListener?.('loadingdone', onFonts);
  }, [roll, value]);
  const n = roll ? (
    <bdi
      ref={bdiRef}
      className="rc-fig-roll"
      role="img"
      aria-label={unit ? `${value} ${unit}` : value}
      style={{ '--rc-roll-n': [...value].filter((c) => !/\s/.test(c)).length } as CSSProperties}
    >
      {/* An amount reads left to right in any page; boxes of their own would otherwise be reordered in an RTL run. */}
      <span dir="ltr" className="rc-fig-num">
        {[...value].map((c, i) =>
          /\s/.test(c) ? (
            c
          ) : (
            <span key={i} className="rc-fig-c" aria-hidden="true" style={{ '--c': place++ } as CSSProperties}>
              {c}
            </span>
          ),
        )}
      </span>
      {unitEl}
    </bdi>
  ) : (
    <bdi>
      {value}
      {unitEl}
    </bdi>
  );
  return (
    <span
      id={id}
      className={`rc-figure rc-figure--${size} ${className}`.trim()}
      data-text={text ? '' : undefined}
      style={style}
    >
      {shift ? (
        <Ink as="span" className="rc-figure-n rc-t-figure" style={nStyle}>
          {n}
        </Ink>
      ) : (
        <span className="rc-figure-n rc-t-figure" style={nStyle}>
          {n}
        </span>
      )}
      {scale && amount !== undefined ? <ScaleNote usd={amount} /> : null}
      {label ? <span className="rc-figure-k">{label}</span> : null}
    </span>
  );
}
