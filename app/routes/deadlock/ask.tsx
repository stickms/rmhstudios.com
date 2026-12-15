import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { STACK_CARD_ALT, assetsLoader } from '@features/deadlock/ui/route-loaders';
import { AskPage } from '@features/deadlock/ui/AskPage';

export const Route = createFileRoute('/deadlock/ask')({
  head: definePage({
    path: '/deadlock/ask',
    imageAlt: STACK_CARD_ALT,
    title: 'Ask the build advisor | RMH Deadlock',
    description: 'Ask for a Deadlock build, a counter or how to play into a hero, answered from current match data.',
    noIndex: true,
  }),
  loader: assetsLoader,
  component: AskPage,
});
