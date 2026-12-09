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
  className = '',
}: FigureProps) {
  const style = {
    '--rc-fig-em': Math.max(1, figureEm(value, unit)),
  } as CSSProperties;
  const nStyle = transitionName ? ({ viewTransitionName: transitionName } as CSSProperties) : undefined;
  const text = !/\d/.test(value);
  // `<bdi>`: the number takes its direction from its own text, so "$35 million" or "20+" reads the same in a
  // right-to-left page (an Arabic figure is right to left by its own letters) while the box still aligns to the start.
  const n = (
    <bdi>
      {value}
      {unit ? (
        <>
          {' '}
          <span className="rc-figure-unit">{unit}</span>
        </>
      ) : null}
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
