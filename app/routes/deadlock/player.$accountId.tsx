import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { assetsLoader } from '@features/deadlock/ui/route-loaders';
import { PlayerPage } from '@features/deadlock/ui/PlayerPage';

type PlayerParams = { accountId: string };

export const Route = createFileRoute('/deadlock/player/$accountId')({
  // Only the picture list is awaited (ui/route-loaders.ts).
  loader: assetsLoader,
  head: definePage<undefined, PlayerParams>({
    path: ({ params }) => `/deadlock/player/${params.accountId}`,
    title: 'Player record | RMH Deadlock',
    description: 'A Deadlock player’s record: win rate, KDA, souls, rank, heroes and matches.',
    imageAlt: 'A Deadlock player’s record card: rank, win rate, KDA, souls and form.',
    ogCard: ({ params }) => ({ kind: 'deadlock-player', id: params.accountId }),
  }),
  component: function PlayerRoute() {
    const { accountId } = Route.useParams();
    return <PlayerPage key={accountId} accountId={accountId} />;
  },
});
