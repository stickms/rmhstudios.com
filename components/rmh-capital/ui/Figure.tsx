/**
 * An amount or a count, printed as text (never drawn by a counter), with tabular lining figures. Its width encodes
 * its order of magnitude: pass the real quantity as `amount` (dollars, or whatever it counts) or a 0..1
 * `magnitude`; "$50" is set condensed and "$955 billion" expanded. `shift` sets it in the colour-shifting ink (large
 * sizes only). `transitionName` lets it travel between pages (`rc-deal-<id>`; once per page).
 */
import type { CSSProperties } from 'react';
import { magnitudeOf } from './magnitude';

export type FigureSize = 'giant' | 'large' | 'medium' | 'small';

export interface FigureProps {
  value: string;
  unit?: string;
  label?: string;
  amount?: number;
  magnitude?: number;
  size?: FigureSize;
  shift?: boolean;
  transitionName?: string;
  /** An id on the figure, for a link that names its description by it. */
  id?: string;
  className?: string;
}

export function Figure({
  value,
  unit,
  label,
  amount,
  magnitude,
  size = 'large',
  shift = false,
  transitionName,
  id,
  className = '',
}: FigureProps) {
  const m = magnitude ?? (amount === undefined ? 0.5 : magnitudeOf(amount));
  const style = { '--rc-mag': Math.round(m * 1000) / 1000 } as CSSProperties;
  const nStyle = transitionName ? ({ viewTransitionName: transitionName } as CSSProperties) : undefined;
  return (
    <span id={id} className={`rc-figure rc-figure--${size} ${className}`.trim()} style={style}>
      <span className={`rc-figure-n rc-t-figure${shift ? ' rc-shift' : ''}`} style={nStyle}>
        {value}
        {unit ? (
          <>
            {' '}
            <span className="rc-figure-unit">{unit}</span>
          </>
        ) : null}
      </span>
      {label ? <span className="rc-figure-k">{label}</span> : null}
    </span>
  );
}
