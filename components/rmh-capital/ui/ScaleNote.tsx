/**
 * A small log strip under a money figure: the Deals axis from $1 to $10 trillion, a tick for each power of ten (a
 * longer one at each thousand: thousand, million, billion, trillion), this amount's dot in the signal colour, and the
 * two end labels. It is the site's one drawing of the axis in miniature (the deal page's lead can use it too, with the
 * other deals as hollow dots through `others`).
 *
 * Server-rendered DOM and CSS (styles/ui.css, `.rc-scale-note`), no motion. `aria-hidden`: the figure above it already
 * says the amount. Positions are logical (`inset-inline-start`), so right to left puts $1 on the right; each end label is a `<bdi>`, so "$10 trillion" keeps its own order. About 10rem
 * wide on its own; it stretches to its container, so inside `<Figure scale>` it is as wide as the figure.
 */
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { usdInWords } from '../content/amounts';
import { DECADES, magnitudeOf } from './magnitude';

export interface ScaleNoteProps {
  /** The amount in US dollars. */
  usd: number;
  /** Other amounts to mark as hollow dots on the same strip (the deal page marks the other deals). */
  others?: number[];
  className?: string;
}

/** Where `usd` sits on the strip, in percent of its length from the $1 end: 0 at $1 or less, 100 at $10 trillion or more. */
export function scaleNotePosition(usd: number): number {
  return Math.round(magnitudeOf(usd) * 10000) / 100;
}

const at = (p: number) => ({ '--p': p }) as CSSProperties;

export function ScaleNote({ usd, others = [], className = '' }: ScaleNoteProps) {
  const { t, i18n } = useTranslation('c-rmh-capital');
  return (
    <span className={`rc-scale-note ${className}`.trim()} aria-hidden="true">
      <span className="rc-scale-note-axis">
        {Array.from({ length: DECADES + 1 }, (_, k) => (
          <span
            key={k}
            className="rc-scale-note-tick"
            data-major={k % 3 === 0 ? '' : undefined}
            style={at(Math.round((k / DECADES) * 10000) / 100)}
          />
        ))}
        {others.map((o, k) => (
          <span key={k} className="rc-scale-note-dot rc-scale-note-dot--other" style={at(scaleNotePosition(o))} />
        ))}
        <span className="rc-scale-note-dot" style={at(scaleNotePosition(usd))} />
      </span>
      <span className="rc-scale-note-ends rc-t-axis">
        <bdi>{usdInWords(t, 1, i18n.language)}</bdi>
        <bdi>{usdInWords(t, 10 ** DECADES, i18n.language)}</bdi>
      </span>
    </span>
  );
}
