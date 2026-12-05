/**
 * RMH Music songbook route — `/rmhmusic/songs/import`: import sheet music from a picture or PDF (ImportScreen). The layout
 * route (`rmhmusic.tsx`) already gates auth and applies the app theme, as for Practice.
 */

import { createFileRoute } from '@tanstack/react-router';
import { noindexHead } from '@/lib/seo';
import { GameErrorBoundary } from '@/components/shared/GameErrorBoundary';
import { GameLoadingFallback } from '@/components/shared/GameLoadingFallback';

// Static, not `lazy()`: Start already splits this route's component into its own
// chunk and loads it BEFORE hydrating (docs/archive/2026/fouc-audit-2026-10-06.md §13).
import { ImportScreen } from '@/components/rmhmusic/import/ImportScreen';
import { ArrivalSuspense } from '@/components/ui/arrive';

export const Route = createFileRoute('/rmhmusic/songs/import')({
  head: () => noindexHead('RMHMusic Import Sheet Music'),
  component: ImportSongRoute,
});

function ImportSongRoute() {
  return (
    <GameErrorBoundary gameName="RMH Music">
      <ArrivalSuspense fallback={<GameLoadingFallback background="var(--app-bg)" foreground="var(--app-text)" />}>
        <ImportScreen />
      </ArrivalSuspense>
    </GameErrorBoundary>
  );
}
