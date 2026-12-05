/**
 * RMH Music score editor route — `/rmhmusic/songs/<id>/edit`: write a song's staff and tab
 * (EditorLoader). The layout route (`rmhmusic.tsx`) already gates auth and applies the app theme.
 */

import { createFileRoute } from '@tanstack/react-router';
import { noindexHead } from '@/lib/seo';
import { GameErrorBoundary } from '@/components/shared/GameErrorBoundary';
import { GameLoadingFallback } from '@/components/shared/GameLoadingFallback';

// Static, not `lazy()`: Start already splits this route's component into its own
// chunk and loads it BEFORE hydrating (docs/archive/2026/fouc-audit-2026-10-06.md §13).
import { EditorLoader } from '@/components/rmhmusic/learn/songs/EditorLoader';
import { ArrivalSuspense } from '@/components/ui/arrive';

export const Route = createFileRoute('/rmhmusic/songs/$songId/edit')({
  head: () => noindexHead('RMHMusic Edit Song'),
  component: EditSongRoute,
});

function EditSongRoute() {
  const { songId } = Route.useParams();
  return (
    <GameErrorBoundary gameName="RMH Music">
      <ArrivalSuspense fallback={<GameLoadingFallback background="var(--app-bg)" foreground="var(--app-text)" />}>
        <EditorLoader songId={songId} />
      </ArrivalSuspense>
    </GameErrorBoundary>
  );
}
