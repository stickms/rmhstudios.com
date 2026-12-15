import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { STACK_CARD_ALT, stackLoader } from '@features/deadlock/ui/route-loaders';
import { StackRosterPage } from '@features/deadlock/ui/StackRoster';

export const Route = createFileRoute('/deadlock/stack')({
  head: definePage({
    path: '/deadlock/stack',
    title: 'Members | RMH Deadlock',
    description: 'Everyone on the RMH Stack in Deadlock, with callsigns, ranks and records.',
    imageAlt: STACK_CARD_ALT,
  }),
  loader: stackLoader,
  component: StackRosterPage,
});
