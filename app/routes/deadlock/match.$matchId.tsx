import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { MatchPage } from '@features/deadlock/ui/MatchPage';

type MatchParams = { matchId: string };

export const Route = createFileRoute('/deadlock/match/$matchId')({
  // Only the picture list is awaited, and the loader's code is fetched on demand (ui/load.ts).
  loader: async ({ context }) => {
    const { loadAssets } = await import('@features/deadlock/ui/load');
    await loadAssets(context.queryClient);
    return undefined;
  },
  head: definePage<undefined, MatchParams>({
    path: ({ params }) => `/deadlock/match/${params.matchId}`,
    title: 'Match scoreboard | RMH Deadlock',
    description: 'A Deadlock match scoreboard: both teams, every player’s line and final build.',
    imageAlt:
      'A Deadlock match card: the winning side, the length, and both teams’ players with their kills, deaths, assists and souls.',
    ogCard: ({ params }) => ({ kind: 'deadlock-match', id: params.matchId }),
  }),
  component: function MatchRoute() {
    const { matchId } = Route.useParams();
    return <MatchPage key={matchId} matchId={matchId} />;
  },
});
