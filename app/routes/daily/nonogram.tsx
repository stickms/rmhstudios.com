import { createFileRoute } from '@tanstack/react-router';
import { GameErrorBoundary } from '@/components/shared/GameErrorBoundary';
import { GameLoadingFallback } from '@/components/shared/GameLoadingFallback';
import { buildMeta } from '@/lib/seo';

// Static, not `lazy()`: Start already splits this route's component into its own
// chunk and loads it BEFORE hydrating (see globeset.tsx for the reason).
import { NonogramGame } from '@/components/daily-puzzles/NonogramGame';
import { ArrivalSuspense } from '@/components/ui/arrive';

const PATH = '/daily/nonogram';

function NonogramPage() {
  return (
    <GameErrorBoundary gameName="Nonogram">
      <ArrivalSuspense fallback={<GameLoadingFallback background="var(--site-bg)" foreground="var(--site-text)" />}>
        <NonogramGame />
      </ArrivalSuspense>
    </GameErrorBoundary>
  );
}

export const Route = createFileRoute('/daily/nonogram')({
  // Meta without `buildCanonical`, as every daily puzzle: the `/daily` layout route emits the hub's canonical and
  // `lib/sitemap.ts` classifies this path `duplicate` (the content rotates every night).
  head: () => ({
    meta: buildMeta({
      title: 'Nonogram | Daily Puzzles | RMH Studios',
      description: "Fill today's grid from the clues in the daily Nonogram. One solution, no guessing.",
      path: PATH,
    }),
  }),
  component: NonogramPage,
});
