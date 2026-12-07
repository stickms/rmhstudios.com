/**
 * One panel's stretch of the company arc, with its station marked. Place it in a panel with
 * `className="rc-arc-host"` (styles/ui.css sizes the band above the foot); the line draws itself in as it enters
 * (a clip-path wipe, styles/motion.css: a dash draw does not survive the stretched viewBox and its non-scaling stroke)
 * and the colour runs from this station's ink to the next one's.
 */
import { useId } from 'react';
import type { CSSProperties } from 'react';
import { arcColor, arcSegment, arcY } from './arc-math';

export interface ArcSegmentProps {
  index: number;
  count: number;
  className?: string;
}

export function ArcSegment({ index, count, className = '' }: ArcSegmentProps) {
  const id = useId().replace(/[^a-zA-Z0-9_-]/g, '');
  const grad = `rc-arc-${id}`;
  const style = { '--rc-y': Math.round(arcY(index, count) * 100) / 100 } as CSSProperties;
  return (
    <span className={`rc-arc ${className}`.trim()} style={style} aria-hidden="true">
      <svg className="rc-arc-svg" viewBox="0 0 100 100" preserveAspectRatio="none" focusable="false">
        <defs>
          <linearGradient id={grad} x1="0" y1="0" x2="100" y2="0" gradientUnits="userSpaceOnUse">
            <stop offset="0" stopColor={arcColor(index, count)} />
            <stop offset="1" stopColor={arcColor(index + 1, count)} />
          </linearGradient>
        </defs>
        <path
          className="rc-arc-path"
          d={arcSegment(index, count)}
          fill="none"
          stroke={`url(#${grad})`}
          strokeWidth="2"
          vectorEffect="non-scaling-stroke"
        />
      </svg>
      <span className="rc-arc-drop" />
      <span className="rc-arc-dot" style={{ background: arcColor(index, count) }} />
    </span>
  );
}
