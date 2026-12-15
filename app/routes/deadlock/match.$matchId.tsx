import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { assetsLoader } from '@features/deadlock/ui/route-loaders';
import { MatchPage } from '@features/deadlock/ui/MatchPage';

type MatchParams = { matchId: string };

export const Route = createFileRoute('/deadlock/match/$matchId')({
  // Only the picture list is awaited (ui/route-loaders.ts).
  loader: assetsLoader,
  head: definePage<undefined, MatchParams>({
    path: ({ params }) => `/deadlock/match/${params.matchId}`,
    title: 'Match scoreboard | RMH Deadlock',
    description: 'A Deadlock match scoreboard: both teams, every player’s line and final build.',
    imageAlt: 'A Deadlock match card: both teams with their kills, deaths, assists and souls.',
    ogCard: ({ params }) => ({ kind: 'deadlock-match', id: params.matchId }),
  }),
  component: function MatchRoute() {
    const { matchId } = Route.useParams();
    return <MatchPage key={matchId} matchId={matchId} />;
  },
});
