import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { STACK_CARD_ALT, stackLoader } from '@features/deadlock/ui/route-loaders';
import { StackPage } from '@features/deadlock/ui/StackPage';

export const Route = createFileRoute('/deadlock/')({
  head: definePage({
    path: '/deadlock',
    imageAlt: STACK_CARD_ALT,
    title: 'The RMH Stack | RMH Deadlock',
    description:
      'Deadlock win rates, kills, souls and ranks for every RMH Stack member, with a leaderboard and a daily briefing.',
  }),
  loader: stackLoader,
  component: StackPage,
});
