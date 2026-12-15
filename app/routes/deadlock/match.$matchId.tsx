import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { assetsQuery } from '@features/deadlock/ui/queries';
import { MatchPage } from '@features/deadlock/ui/MatchPage';

type MatchParams = { matchId: string };

export const Route = createFileRoute('/deadlock/match/$matchId')({
  loader: async ({ context }) => {
    await prefetchRouteQuery(context.queryClient, assetsQuery());
    return undefined;
  },
  head: definePage<undefined, MatchParams>({
    path: ({ params }) => `/deadlock/match/${params.matchId}`,
    title: 'Match scoreboard | RMH Deadlock',
    description: 'A Deadlock match scoreboard: both teams, every player’s line and final build.',
  }),
  component: function MatchRoute() {
    const { matchId } = Route.useParams();
    return <MatchPage key={matchId} matchId={matchId} />;
  },
});
