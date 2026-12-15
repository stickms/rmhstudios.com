import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { StackRosterPage } from '@features/deadlock/ui/StackRoster';

export const Route = createFileRoute('/deadlock/stack')({
  head: definePage({
    path: '/deadlock/stack',
    title: 'The stack’s members | RMH Deadlock',
    description:
      'Everyone on the RMH Stack in Deadlock: names, callsigns, ranks and records, and how ranked, unranked and Street Brawl games count toward impact.',
    imageAlt:
      'The RMH Stack card from the RMH Deadlock tracker: the day’s or week’s leader and the stack’s win rate, KDA and souls.',
  }),
  // The loader's code is fetched on demand, so it stays out of the entry every page downloads (ui/load.ts).
  loader: async ({ context }) => {
    const { loadStack } = await import('@features/deadlock/ui/load');
    await loadStack(context.queryClient);
    return undefined;
  },
  component: StackRosterPage,
});
