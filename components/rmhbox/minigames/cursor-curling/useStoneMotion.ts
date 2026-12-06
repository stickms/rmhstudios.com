/**
 * useStoneMotion — smooths the hub's 15 Hz position broadcasts into a frame-rate slide.
 *
 * The one animation frame loop of Cursor Curling lives here and runs only while `moving` is true: from a stone's launch
 * to the hub's word that everything has stopped (R5, nothing moves at rest). It asks for one frame at a time, cancels
 * the pending frame when `moving` ends and on unmount, and gives up when the hub has gone quiet. It only draws: the
 * hub's last broadcast is always where a stone really is.
 */

import { useEffect, useState } from 'react';
import type { MutableRefObject } from 'react';
import { interpolateStones, interpolationFactor, type Point } from '@/lib/rmhbox/cursor-curling/physics';
import { isStale } from '@/lib/rmhbox/cursor-curling/motion';

/** Where the stones were, where the hub says they are now, and over what time to move between the two. */
export interface MotionTarget {
  from: Point[];
  to: Point[];
  /** `performance.now()` when `to` arrived. */
  startedAt: number;
  duration: number;
  lastMessageAt: number;
}

export function emptyMotion(): MotionTarget {
  return { from: [], to: [], startedAt: 0, duration: 66, lastMessageAt: 0 };
}

export function useStoneMotion(
  moving: boolean,
  epoch: number,
  target: MutableRefObject<MotionTarget>,
  onQuiet: () => void,
): Point[] | null {
  const [shown, setShown] = useState<{ epoch: number; points: Point[] } | null>(null);

  useEffect(() => {
    if (!moving) return undefined;
    let frameId = 0;
    const frame = () => {
      const now = performance.now();
      const m = target.current;
      if (isStale(m.lastMessageAt, now)) {
        onQuiet();
        return;
      }
      const t = interpolationFactor(m.startedAt, m.startedAt + m.duration, now);
      setShown({ epoch, points: interpolateStones(m.from, m.to, t) });
      frameId = requestAnimationFrame(frame);
    };
    frameId = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(frameId);
  }, [moving, epoch, target, onQuiet]);

  return moving && shown && shown.epoch === epoch ? shown.points : null;
}
