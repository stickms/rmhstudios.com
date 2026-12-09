/**
 * One panel's stretch of the company arc, with its station. Put it first in a panel (the panel's stylesheet sizes
 * the band, `.rc-arc`, across the panel's full width). The line is one curve across all the panels: the station sits
 * in the middle of the panel, the segment runs from there to the next panel's station (a panel's width on), and the
 * half panel before it is the tail of the segment before, drawn again here, so the join has no gap whatever the
 * panels' width. `count` is the number of segments (the stations less one): the last panel has its station and the
 * tail, and the line ends at its dot.
 *
 * Each segment is drawn twice: lighter (the whole line), and in full colour under a mask whose width is the custom
 * property `--f` (0 to 1) on its `[data-arc-ink]` element. The ball (journey/businesses/ArcBall) writes `--f`, so
 * the travelled part ends at the ball. A hairline drops from the station to the panel's picture. Children go in the
 * band (the ball rides in the first one).
 */
import { useId } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { arcColor, arcSegment, arcY } from './arc-math';

export interface ArcSegmentProps {
  /** This panel's station, 0 to `count`. */
  index: number;
  /** The number of segments: one less than the number of stations. */
  count: number;
  className?: string;
  children?: ReactNode;
}

function Line({ seg, count, tail }: { seg: number; count: number; tail?: boolean }) {
  const id = useId().replace(/[^a-zA-Z0-9_-]/g, '');
  const grad = `rc-arc-${id}`;
  const d = arcSegment(seg, count);
  return (
    <span className={tail ? 'rc-arc-line rc-arc-line--tail' : 'rc-arc-line'}>
      <svg className="rc-arc-svg rc-arc-svg--faint" viewBox="0 0 100 100" preserveAspectRatio="none" focusable="false">
        <defs>
          <linearGradient id={grad} x1="0" y1="0" x2="100" y2="0" gradientUnits="userSpaceOnUse">
            <stop offset="0" stopColor={arcColor(seg, count)} />
            <stop offset="1" stopColor={arcColor(seg + 1, count)} />
          </linearGradient>
        </defs>
        <path d={d} fill="none" stroke={`url(#${grad})`} strokeWidth="2.5" vectorEffect="non-scaling-stroke" />
      </svg>
      <span className="rc-arc-ink" data-arc-ink={seg}>
        <svg className="rc-arc-svg" viewBox="0 0 100 100" preserveAspectRatio="none" focusable="false">
          <path d={d} fill="none" stroke={`url(#${grad})`} strokeWidth="2.5" vectorEffect="non-scaling-stroke" />
        </svg>
      </span>
    </span>
  );
}

export function ArcSegment({ index, count, className = '', children }: ArcSegmentProps) {
  const style = { '--rc-y': Math.round(arcY(index, count) * 100) / 100, '--rc-arc-c': arcColor(index, count) } as CSSProperties;
  return (
    <span className={`rc-arc ${className}`.trim()} style={style} aria-hidden="true">
      <span className="rc-arc-clip">
        {index > 0 ? <Line seg={index - 1} count={count} tail /> : null}
        {index < count ? <Line seg={index} count={count} /> : null}
      </span>
      <span className="rc-arc-drop" />
      <span className="rc-arc-dot" data-arc-dot={index} data-on={index === 0 ? '' : undefined} />
      {children}
    </span>
  );
}
