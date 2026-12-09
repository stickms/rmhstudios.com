/**
 * Mounts the library's reading strip (L3 challenge, L7 shelves, L1 highlights)
 * for signed-in members, after idle. A wrapper rather than a `lazy()` in the
 * route module, which the FOUC contract forbids; the strip's code is only
 * fetched once this decides to render it.
 *
 * Until then its space is held from the first paint (M6): the reserve is the
 * strip's own shape (the challenge heading, the goal's skeleton, the links
 * line), so the shelves below never move when the strip and then its goal land.
 */

import { lazy } from 'react';
import { ArrivalSuspense } from '@/components/ui/arrive';
import { Skeleton } from '@/components/ui/skeleton';
import { useSession } from '@/components/Providers';
import { useIdleReady } from '@/hooks/useIdleReady';
import { ChallengeSkeleton } from './ChallengeSkeleton';

const LibraryReadingStrip = lazy(() => import('./LibraryReadingStrip'));

export function LibraryReadingMount() {
  const { data } = useSession();
  const idle = useIdleReady();
  if (!data) return null;
  if (!idle) return <ReadingStripReserve />;
  return (
    // No wrapper fade (wrap={false}): the strip's first render is ChallengePanel's pending state, the same shape as the
    // reserve, and fading a placeholder in over a placeholder blanks the area for a frame and then fades the heading a
    // second time when the goal lands. The heading and links land solid; ChallengePanel fades the goal once, when it
    // replaces ChallengeSkeleton.
    <ArrivalSuspense wrap={false} fallback={<ReadingStripReserve />}>
      <LibraryReadingStrip />
    </ArrivalSuspense>
  );
}

/** The strip's shape while its code and the goal load: LibraryReadingStrip and ChallengePanel's pending state. */
function ReadingStripReserve() {
  return (
    <div className="mb-4 w-full space-y-2" aria-hidden data-skeleton="">
      <section className="rule-section">
        <div className="lib-challenge__title text-lg font-semibold">
          <Skeleton className="skeleton-line w-56" />
        </div>
        <ChallengeSkeleton />
      </section>
      <div className="text-sm">
        <Skeleton className="skeleton-line w-48" />
      </div>
    </div>
  );
}
