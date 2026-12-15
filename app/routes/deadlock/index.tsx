import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { assetsQuery, stackQuery } from '@features/deadlock/ui/queries';
import { StackPage } from '@features/deadlock/ui/StackPage';

export const Route = createFileRoute('/deadlock/')({
  head: definePage({
    path: '/deadlock',
    title: 'The RMH Stack | RMH Deadlock',
    description:
      'Deadlock win rates, kills, deaths, assists, souls and ranks for every RMH Stack member, with a leaderboard, match feed and a daily briefing.',
  }),
  loader: async ({ context }) => {
    await Promise.all([
      prefetchRouteQuery(context.queryClient, stackQuery()),
      prefetchRouteQuery(context.queryClient, assetsQuery()),
    ]);
    return undefined;
  },
  component: StackPage,
});
