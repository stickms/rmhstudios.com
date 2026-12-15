import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { StackPage } from '@features/deadlock/ui/StackPage';

export const Route = createFileRoute('/deadlock/')({
  head: definePage({
    path: '/deadlock',
    imageAlt:
      'The RMH Stack card from the RMH Deadlock tracker: the day’s or week’s leader and the stack’s win rate, KDA and souls.',
    title: 'The RMH Stack | RMH Deadlock',
    description:
      'Deadlock win rates, kills, deaths, assists, souls and ranks for every RMH Stack member, with a leaderboard, match feed and a daily briefing.',
  }),
  // The loader's code is fetched on demand, so it stays out of the entry every page downloads (ui/load.ts).
  loader: async ({ context }) => {
    const { loadStack } = await import('@features/deadlock/ui/load');
    await loadStack(context.queryClient);
    return undefined;
  },
  component: StackPage,
});
