import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { PlayerPage } from '@features/deadlock/ui/PlayerPage';

type PlayerParams = { accountId: string };

export const Route = createFileRoute('/deadlock/player/$accountId')({
  // Only the picture list is awaited, and the loader's code is fetched on demand (ui/load.ts).
  loader: async ({ context }) => {
    const { loadAssets } = await import('@features/deadlock/ui/load');
    await loadAssets(context.queryClient);
    return undefined;
  },
  head: definePage<undefined, PlayerParams>({
    path: ({ params }) => `/deadlock/player/${params.accountId}`,
    title: 'Player record | RMH Deadlock',
    description: 'A Deadlock player’s record: win rate, KDA, souls, rank over time, heroes and every match.',
    imageAlt: 'A Deadlock player’s record card: rank, win rate, KDA, souls a minute, recent form and most played hero.',
    ogCard: ({ params }) => ({ kind: 'deadlock-player', id: params.accountId }),
  }),
  component: function PlayerRoute() {
    const { accountId } = Route.useParams();
    return <PlayerPage key={accountId} accountId={accountId} />;
  },
});
