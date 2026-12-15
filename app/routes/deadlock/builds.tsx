import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { STACK_CARD_ALT, metaLoader, metaSearch } from '@features/deadlock/ui/route-loaders';
import { BuildsPage } from '@features/deadlock/ui/BuildsPage';

export const Route = createFileRoute('/deadlock/builds')({
  validateSearch: metaSearch,
  head: definePage({
    path: '/deadlock/builds',
    imageAlt: STACK_CARD_ALT,
    title: 'Builds | RMH Deadlock',
    description: 'The most played Deadlock community builds for every hero, phase by phase.',
  }),
  loader: metaLoader,
  component: BuildsPage,
});
