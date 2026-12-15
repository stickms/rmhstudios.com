import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { assetsQuery } from '@features/deadlock/ui/queries';
import { PlayerPage } from '@features/deadlock/ui/PlayerPage';

type PlayerParams = { accountId: string };

export const Route = createFileRoute('/deadlock/player/$accountId')({
  // Only the assets are awaited: a lookup of an account off the stack is read live and can take seconds, so the
  // page renders its loading state at once and fills in.
  loader: async ({ context }) => {
    await prefetchRouteQuery(context.queryClient, assetsQuery());
    return undefined;
  },
  head: definePage<undefined, PlayerParams>({
    path: ({ params }) => `/deadlock/player/${params.accountId}`,
    title: 'Player record | RMH Deadlock',
    description: 'A Deadlock player’s record: win rate, KDA, souls, rank over time, heroes and every match.',
  }),
  component: function PlayerRoute() {
    const { accountId } = Route.useParams();
    return <PlayerPage key={accountId} accountId={accountId} />;
  },
});
