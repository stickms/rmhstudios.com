import type { StreakDay } from '@/lib/streak.contract';
import { pilePaths, strokeFor } from './piles';

/** A run of days as the sheets themselves, seen edge on: one line a day, the Sundays in the signal colour. */
export function Pile({
  days,
  width,
  height,
  pitch,
  className,
}: {
  days: readonly StreakDay[];
  width: number;
  height: number;
  pitch: number;
  className?: string;
}) {
  const { week, sunday } = pilePaths(days, width, pitch);
  return (
    <svg
      className={className}
      viewBox={`0 ${-height} ${width} ${height + 1}`}
      strokeWidth={strokeFor(pitch)}
      strokeLinecap="round"
      aria-hidden="true"
      focusable="false"
    >
      <path className="td-pile__week" d={week} />
      <path className="td-pile__sunday" d={sunday} />
    </svg>
  );
}
