/**
 * The reading challenge's loading shape (L3, ./ChallengePanel.tsx), the same height as what replaces it so the
 * library page below it never moves when the goal lands (M6). LibraryChallenge, the library's one-line version, reads
 * the remembered shape too (`useRememberedGoalShape`). The goal has two shapes: the form that sets one, or the
 * progress toward it. Which one a member last saw is kept on this device (`rememberGoalShape`), so their next visit
 * reserves the right one; a first visit reserves the form. Server markup and hydration always draw the form.
 */
import { useSyncExternalStore } from 'react';
import { Skeleton } from '@/components/ui/skeleton';

export type GoalShape = 'form' | 'progress';

const KEY = 'rmh-reading-goal-shape';

function readShape(): GoalShape {
  try {
    return window.localStorage.getItem(KEY) === 'progress' ? 'progress' : 'form';
  } catch {
    return 'form';
  }
}

/** Remember which shape the member's goal took, for the next reserve. */
export function rememberGoalShape(shape: GoalShape) {
  try {
    if (window.localStorage.getItem(KEY) !== shape) window.localStorage.setItem(KEY, shape);
  } catch {
    // Storage blocked: the reserve stays the form.
  }
}

const subscribe = () => () => undefined;

/** The shape this device last saw the member's goal take; the form on the server and during hydration. */
export function useRememberedGoalShape(): GoalShape {
  return useSyncExternalStore(subscribe, readShape, () => 'form' as const);
}

/** The goal's body while it loads: the form's row of controls and its help line, or the progress block. */
export function ChallengeSkeleton() {
  const shape = useRememberedGoalShape();
  if (shape === 'progress') {
    return (
      <div aria-hidden>
        <div className="mt-3 space-y-2">
          <div className="text-2xl font-semibold">
            <Skeleton className="skeleton-line w-48" />
          </div>
          <Skeleton className="h-2.5 w-full rounded-full" />
          <div className="text-sm">
            <Skeleton className="skeleton-line w-56" />
          </div>
          <div className="text-sm">
            <Skeleton className="skeleton-line w-40" />
          </div>
        </div>
        <div className="mt-3 flex flex-wrap items-center gap-2">
          <Skeleton className="h-7 w-24 pointer-coarse:h-11" />
        </div>
      </div>
    );
  }
  // The form at its controls' real sizes (44px fields, the submit button), so it wraps where the form wraps: on a
  // phone the button drops to a second row and the help line takes two.
  return (
    <div aria-hidden>
      <div className="mt-3 flex flex-wrap items-end gap-3">
        <div className="space-y-1">
          <div className="text-sm">
            <Skeleton className="skeleton-line w-24" />
          </div>
          <Skeleton className="h-11 w-28 rounded-site" />
        </div>
        <Skeleton className="h-11 w-32 rounded-site" />
        <Skeleton className="h-9 w-36 rounded-site pointer-coarse:h-11" />
      </div>
      <div className="mt-3 text-sm">
        <Skeleton className="skeleton-line w-full max-w-md" />
        <div className="sm:hidden">
          <Skeleton className="skeleton-line w-2/3" />
        </div>
      </div>
    </div>
  );
}
