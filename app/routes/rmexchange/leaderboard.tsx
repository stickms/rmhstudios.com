/** `/rmexchange/leaderboard`: the season's members ranked by return. */
import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { LeaderboardView } from '@features/rmexchange/ui/Views';

export const Route = createFileRoute('/rmexchange/leaderboard')({
  head: definePage({
    path: '/rmexchange/leaderboard',
    title: 'RMexcHange Leaderboard | RMH Studios',
    // The app's own card: these pages unfurl as RMexcHange, as the trading screen does.
    ogCard: () => ({ kind: 'app', id: 'rmexchange' }),
    description: "This season's RMexcHange traders ranked by return on their play-money accounts.",
  }),
  component: LeaderboardView,
});
