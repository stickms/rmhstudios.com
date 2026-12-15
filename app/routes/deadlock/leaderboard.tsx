import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { STACK_CARD_ALT, metaLoader, metaSearch } from '@features/deadlock/ui/route-loaders';
import { LeaderboardPage } from '@features/deadlock/ui/LeaderboardPage';

export const Route = createFileRoute('/deadlock/leaderboard')({
  validateSearch: metaSearch,
  head: definePage({
    path: '/deadlock/leaderboard',
    imageAlt: STACK_CARD_ALT,
    title: 'Leaderboard | RMH Deadlock',
    description: 'Deadlock’s ranked leaderboards by region and hero, and how players spread across the ranks.',
  }),
  loader: metaLoader,
  component: LeaderboardPage,
});
